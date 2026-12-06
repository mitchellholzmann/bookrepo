use laravel::auth::Auth;
use laravel::config::Section;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Deserialize;
use serde_json::json;

use crate::config::services::Stripe;
use crate::http::handlers::stories;
use crate::models::{Chapter, Contribution, Goal, Story, User};
use crate::support::money;
use crate::support::stripe::{self, NewContribution};

#[laravel::input]
#[validate(anyone)]
pub struct Contribute {
    #[validate(required)]
    amount: String,
    #[validate(max_length(100))]
    name: Option<String>,
    /// A reader with an account is named by it, unless they ask not to be.
    #[serde(default)]
    anonymous: bool,
}

#[derive(Deserialize)]
pub struct Checkout {
    checkout: String,
}

/// The form where someone chooses what to put in for the goal that collects. No account is needed.
pub async fn create(auth: Auth<User>, config: Section<Stripe>, story: Story) -> laravel::Result<Page> {
    let goal = collecting_goal(&config, &story).await?;
    let reader = auth.user().await?;

    head::merge(Head::new().title(format!("Contribute · {}", story.title)));

    Ok(inertia::render(
        "stories/contributions/Create",
        props! {
            story => json!({ "title": story.title, "slug": story.slug }),
            goal => json!({
                "title": goal.title,
                "description": goal.description,
                "target": goal.target,
                "collected": goal.collected().await?,
                "minimum": goal.minimum,
                "currency": goal.currency,
            }),
            suggestions => suggestions(&goal),
            // The name on the account, which is shown unless the reader asks otherwise.
            name => reader.map(|reader| reader.name),
        },
    ))
}

/// Starts the payment at Stripe and sends the giver on to the page where they pay.
pub async fn store(
    auth: Auth<User>,
    config: Section<Stripe>,
    story: Story,
    Valid(form): Valid<Contribute>,
) -> laravel::Result<Redirect> {
    let goal = collecting_goal(&config, &story).await?;

    let Some(amount) = money::price(&form.amount).filter(|amount| *amount >= goal.minimum) else {
        invalid!(amount => format!(
            "Give an amount between {}.{:02} and 9,999.99.",
            goal.minimum / 100,
            goal.minimum % 100
        ));
    };

    let giver = auth.user().await?;
    let name = match &giver {
        Some(giver) => (!form.anonymous).then_some(giver.name.as_str()),
        None => form.name.as_deref().map(str::trim).filter(|name| !name.is_empty()),
    };
    // Stripe puts the id of the checkout in the place of the text between the braces.
    let return_url =
        route!(show, &story, "CHECKOUT_SESSION_ID")?.replace("CHECKOUT_SESSION_ID", "{CHECKOUT_SESSION_ID}");

    let checkout = stripe::start_contribution_checkout(&NewContribution {
        story: &story,
        giver: giver.as_ref(),
        name,
        amount,
        currency: &goal.currency,
        return_url: &return_url,
    })
    .await?;

    Ok(redirect!(show, &story, &checkout.id))
}

/// The page where a contribution is paid. Stripe shows its form inside it, and sends the giver back here afterwards.
pub async fn show(
    config: Section<Stripe>,
    story: Story,
    Params(params): Params<Checkout>,
) -> laravel::Result<Response> {
    let Some(key) = config.key().filter(|_| config.is_set()) else {
        return Err(laravel::abort(404));
    };
    let Some(checkout) = stripe::checkout_session(&params.checkout).await? else {
        return Err(laravel::abort(404));
    };
    let details = &checkout.metadata;
    let (Some(amount), Some(currency)) = (checkout.amount_total, &checkout.currency) else {
        return Err(laravel::abort(404));
    };
    laravel::abort_unless(
        checkout.mode == "payment"
            && details.purpose.as_deref() == Some("contribution")
            && details.story_id == Some(story.id.to_string()),
        404,
    )?;

    match checkout.status.as_str() {
        "open" => {
            head::merge(Head::new().title(format!("Contribute · {}", story.title)));

            Ok(inertia::render(
                "stories/contributions/Show",
                props! {
                    story => json!({ "title": story.title, "slug": story.slug }),
                    amount,
                    currency,
                    stripe_key => key,
                    client_secret => checkout.client_secret,
                },
            )
            .into_response())
        }
        "complete" => {
            // Stripe reports the payment too, but that can arrive after the giver is back.
            Contribution::record(&checkout).await?;

            let amount = money::display(amount, currency);
            let status = if stories::purchase::is_paid(&checkout) {
                format!(
                    "Thank you! Your contribution of {amount} to the chapter goals of {} came through.",
                    story.title
                )
            } else {
                format!(
                    "Thank you! Your contribution of {amount} to the chapter goals of {} is on its way. It counts when the bank has paid it, which can take a few days.",
                    story.title
                )
            };

            Ok(redirect!(stories::show, &story).with("status", status).into_response())
        }
        // The time to pay ran out.
        _ => Ok(redirect!(create, &story).into_response()),
    }
}

/// The goal that money for this story goes to first. There is nothing to give to when the site
/// takes no payments, when readers cannot open the story or when no goal collects.
pub(super) async fn collecting_goal(config: &Stripe, story: &Story) -> laravel::Result<Goal> {
    laravel::abort_unless(config.is_set(), 404)?;
    laravel::abort_unless(story.chapters().filter(Chapter::is_out()).exists().await?, 404)?;

    match story.collecting_goal().await? {
        Some(goal) => Ok(goal),
        None => Err(laravel::abort(404)),
    }
}

/// Amounts to pick with one click, in cents. None of them is below the least the goal takes.
fn suggestions(goal: &Goal) -> Vec<u32> {
    let lowest = goal.minimum.max(500);

    [1, 2, 5]
        .into_iter()
        .map(|times| lowest.saturating_mul(times))
        .filter(|amount| money::PRICES.contains(amount))
        .collect()
}
