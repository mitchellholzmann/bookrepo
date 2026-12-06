//! The calls this site makes to Stripe, and the parts of Stripe's answers it reads.

use laravel::http::client::{self, PendingRequest};
use laravel::model::update;
use laravel::prelude::*;
use serde::Deserialize;

use crate::config::services::Stripe;
use crate::models::{Book, Chapter, Share, Story, Tier, User, Writer};

/// The version of Stripe's API that these calls were written against.
const VERSION: &str = "2026-11-18.endive";

#[derive(Deserialize)]
struct Created {
    id: String,
}

#[derive(Deserialize)]
pub struct CheckoutSession {
    pub id: String,
    /// What the checkout is for: `subscription` for a membership, `setup` for a new way to pay,
    /// `payment` for money that is paid once.
    pub mode: String,
    pub status: String,
    /// Whether the money has come in: `paid`, or `unpaid` while the reader has not paid or the bank is still busy.
    #[serde(default)]
    pub payment_status: Option<String>,
    /// Stripe's id of the payment, once the reader has paid.
    #[serde(default)]
    pub payment_intent: Option<String>,
    #[serde(default)]
    pub amount_total: Option<u32>,
    #[serde(default)]
    pub currency: Option<String>,
    #[serde(default)]
    pub customer_details: Option<CustomerDetails>,
    #[serde(default)]
    pub metadata: CheckoutMetadata,
    pub client_secret: Option<String>,
    pub customer: Option<String>,
    /// Only filled in by [`checkout_session`], which asks Stripe for the whole subscription.
    pub subscription: Option<Subscription>,
    /// Only filled in by [`checkout_session`], for a checkout that saves a way to pay.
    pub setup_intent: Option<SetupIntent>,
}

/// What the person who pays filled in at the checkout.
#[derive(Deserialize)]
pub struct CustomerDetails {
    pub email: Option<String>,
}

/// What this site wrote on the checkout of something that is paid once.
#[derive(Default, Deserialize)]
pub struct CheckoutMetadata {
    /// `donation` for a donation, `purchase` for a chapter, a story or a book and `contribution`
    /// for the chapter goals of a story. Other checkouts leave it out.
    pub purpose: Option<String>,
    pub writer_id: Option<String>,
    pub story_id: Option<String>,
    /// Left out when a whole story or a book is bought.
    pub chapter_id: Option<String>,
    /// Only there when a book is bought.
    pub book_id: Option<String>,
    /// Left out for someone who was not logged in.
    pub user_id: Option<String>,
    pub name: Option<String>,
    pub message: Option<String>,
}

/// A donation that someone is about to pay for.
pub struct NewDonation<'a> {
    pub writer: &'a Writer,
    pub giver: Option<&'a User>,
    pub name: Option<&'a str>,
    pub message: Option<&'a str>,
    pub amount: u32,
    pub currency: &'a str,
    pub return_url: &'a str,
}

/// A contribution to the chapter goals of a story that someone is about to pay for.
pub struct NewContribution<'a> {
    pub story: &'a Story,
    pub giver: Option<&'a User>,
    /// Left out for someone who does not want to be named.
    pub name: Option<&'a str>,
    pub amount: u32,
    pub currency: &'a str,
    pub return_url: &'a str,
}

/// A chapter, a whole story or a book that a reader is about to pay for.
pub struct NewPurchase<'a> {
    pub buyer: &'a User,
    pub story: &'a Story,
    /// Empty when the whole story or a book is bought.
    pub chapter: Option<&'a Chapter>,
    /// A book of the story, when that is what is bought.
    pub book: Option<&'a Book>,
    pub amount: u32,
    pub currency: &'a str,
    pub return_url: &'a str,
}

/// Stripe's record of saving a way to pay without charging it.
#[derive(Deserialize)]
pub struct SetupIntent {
    pub status: String,
    pub payment_method: Option<String>,
}

/// A way to pay that Stripe keeps for a reader, such as a card.
#[derive(Deserialize)]
pub struct PaymentMethod {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub card: Option<Card>,
}

#[derive(Deserialize)]
pub struct Card {
    pub brand: String,
    pub last4: String,
    pub exp_month: u8,
    pub exp_year: u16,
}

#[derive(Deserialize)]
struct List<T> {
    data: Vec<T>,
}

#[derive(Deserialize)]
struct Started {
    client_secret: Option<String>,
}

#[derive(Deserialize)]
pub struct Subscription {
    pub id: String,
    pub status: String,
    pub cancel_at_period_end: bool,
    pub ended_at: Option<i64>,
    /// The id of the newest invoice. For a subscription that is behind, that is the one still to pay.
    #[serde(default)]
    pub latest_invoice: Option<String>,
    #[serde(default)]
    pub cancellation_details: Option<CancellationDetails>,
    #[serde(default)]
    pub metadata: Metadata,
    pub items: Items,
}

#[derive(Deserialize)]
pub struct CancellationDetails {
    /// Why Stripe ended the subscription or is going to: `cancellation_requested` when someone
    /// asked for it, `payment_failed` when the payment kept failing, or `payment_disputed`.
    pub reason: Option<String>,
}

/// What this site wrote on a subscription: who started it and for which tier.
#[derive(Default, Deserialize)]
pub struct Metadata {
    pub user_id: Option<String>,
    pub tier_id: Option<String>,
    /// The lower tier the reader goes to, and the moment the paid month is over and they do.
    pub next_tier_id: Option<String>,
    pub next_tier_from: Option<String>,
    /// What the tier in `tier_id` costs the reader, while the subscription already holds the price of the next one.
    pub tier_price: Option<String>,
}

#[derive(Deserialize)]
pub struct Items {
    pub data: Vec<Item>,
}

#[derive(Deserialize)]
pub struct Item {
    pub id: String,
    pub current_period_start: i64,
    pub current_period_end: i64,
    pub price: Price,
}

#[derive(Deserialize)]
pub struct Price {
    pub unit_amount: u32,
    pub currency: String,
}

/// What Stripe charges a customer in one go, such as a month of a membership.
#[derive(Deserialize)]
pub struct Invoice {
    pub id: String,
    pub number: Option<String>,
    pub currency: String,
    pub amount_paid: u32,
    /// The page Stripe keeps for the invoice, with the receipt to download. The address stops working after a while.
    #[serde(default)]
    pub hosted_invoice_url: Option<String>,
    #[serde(default)]
    pub status_transitions: StatusTransitions,
    #[serde(default)]
    pub parent: Option<InvoiceParent>,
}

#[derive(Default, Deserialize)]
pub struct StatusTransitions {
    pub paid_at: Option<i64>,
}

/// What an invoice was made for.
#[derive(Deserialize)]
pub struct InvoiceParent {
    pub subscription_details: Option<SubscriptionDetails>,
}

#[derive(Deserialize)]
pub struct SubscriptionDetails {
    pub subscription: String,
}

impl Invoice {
    /// The id of the subscription this invoice is for, when it is for one.
    pub fn subscription(&self) -> Option<&str> {
        let details = self.parent.as_ref()?.subscription_details.as_ref()?;

        Some(&details.subscription)
    }
}

/// A tier at the price a member pays for it every month.
pub struct Offer<'a> {
    pub tier_id: u64,
    pub product: &'a str,
    pub price: u32,
    pub currency: &'a str,
}

fn api() -> laravel::Result<PendingRequest> {
    let config = laravel::config();
    let Some(secret) = config.section::<Stripe>().secret() else {
        return Err(laravel::abort(503));
    };

    Ok(client::base_url("https://api.stripe.com/v1")
        .token(secret)
        .header("Stripe-Version", VERSION)
        .timeout(15.seconds()))
}

pub async fn create_customer(user: &User) -> laravel::Result<String> {
    let customer: Created = api()?
        .post("/customers")
        .form([
            ("email", user.email.clone()),
            ("name", user.name.clone()),
            ("metadata[user_id]", user.id.to_string()),
        ])
        .ensure_successful()
        .await?
        .json()?;

    Ok(customer.id)
}

/// The product a tier is at Stripe, made the first time it is needed.
/// What the tier costs is said again at every checkout and every change.
pub async fn product_of(tier: &mut Tier) -> laravel::Result<String> {
    if let Some(product) = &tier.stripe_product_id {
        return Ok(product.clone());
    }

    let product: Created = api()?
        .post("/products")
        .form([("name", tier.name.clone()), ("metadata[tier_id]", tier.id.to_string())])
        .ensure_successful()
        .await?
        .json()?;

    update!(tier {
        stripe_product_id: Some(product.id.clone())
    })
    .await?;

    Ok(product.id)
}

pub async fn rename_product(product: &str, name: &str) -> laravel::Result<()> {
    api()?
        .post(format!("/products/{product}"))
        .form([("name", name)])
        .ensure_successful()
        .await?;

    Ok(())
}

/// Starts a checkout that is shown inside a page of the site, for a membership that is paid every month.
pub async fn start_membership_checkout(
    customer: &str,
    product: &str,
    user: &User,
    tier: &Tier,
    price: u32,
    currency: &str,
    return_url: &str,
) -> laravel::Result<CheckoutSession> {
    let session = api()?
        .post("/checkout/sessions")
        .form([
            ("mode", "subscription".to_string()),
            ("ui_mode", "embedded_page".to_string()),
            ("customer", customer.to_string()),
            ("return_url", return_url.to_string()),
            ("line_items[0][quantity]", "1".to_string()),
            ("line_items[0][price_data][product]", product.to_string()),
            ("line_items[0][price_data][currency]", currency.to_string()),
            ("line_items[0][price_data][unit_amount]", price.to_string()),
            ("line_items[0][price_data][recurring][interval]", "month".to_string()),
            ("subscription_data[metadata][user_id]", user.id.to_string()),
            ("subscription_data[metadata][tier_id]", tier.id.to_string()),
        ])
        .ensure_successful()
        .await?
        .json()?;

    Ok(session)
}

pub async fn subscription(id: &str) -> laravel::Result<Subscription> {
    let subscription = api()?
        .get(format!("/subscriptions/{id}"))
        .ensure_successful()
        .await?
        .json()?;

    Ok(subscription)
}

/// Puts a subscription on a higher tier at once. A new paid month starts now, and Stripe takes what is
/// left of the month that was paid before off the first payment.
///
/// Gives nothing back when that payment does not come through. The subscription is then as it was.
pub async fn raise_tier(subscription: &Subscription, offer: &Offer<'_>) -> laravel::Result<Option<Subscription>> {
    let mut form = item_at_price(subscription, offer)?;
    form.extend(tiers_written(offer.tier_id, None));
    form.extend([
        ("proration_behavior", "always_invoice".to_string()),
        ("billing_cycle_anchor[type]", "now".to_string()),
        ("payment_behavior", "error_if_incomplete".to_string()),
    ]);

    let response = api()?
        .post(format!("/subscriptions/{}", subscription.id))
        .form(form)
        .await?;

    if response.status() == 402 {
        return Ok(None);
    }

    Ok(Some(response.ensure_successful()?.json()?))
}

/// Makes a subscription cost what a lower tier costs from the next payment on. Nothing is paid or paid
/// back now. The reader keeps the tier they have, at `kept_price`, until the paid month is over.
pub async fn lower_tier_later(
    subscription: &Subscription,
    kept_tier_id: u64,
    kept_price: u32,
    offer: &Offer<'_>,
) -> laravel::Result<Subscription> {
    let Some(item) = subscription.items.data.first() else {
        return Err(laravel::abort(502));
    };
    let next = Next {
        tier_id: offer.tier_id,
        from: item.current_period_end,
        kept_price,
    };

    let mut form = item_at_price(subscription, offer)?;
    form.extend(tiers_written(kept_tier_id, Some(next)));
    form.push(("proration_behavior", "none".to_string()));

    change(subscription, form).await
}

/// Takes back a change to a lower tier that has not happened yet. The offer is the tier the reader has,
/// at the price they paid for it before.
pub async fn keep_tier(subscription: &Subscription, offer: &Offer<'_>) -> laravel::Result<Subscription> {
    let mut form = item_at_price(subscription, offer)?;
    form.extend(tiers_written(offer.tier_id, None));
    form.push(("proration_behavior", "none".to_string()));

    change(subscription, form).await
}

type Form = Vec<(&'static str, String)>;

struct Next {
    tier_id: u64,
    from: i64,
    kept_price: u32,
}

/// The fields that put the one item of a subscription on the price of a tier.
fn item_at_price(subscription: &Subscription, offer: &Offer<'_>) -> laravel::Result<Form> {
    let Some(item) = subscription.items.data.first() else {
        return Err(laravel::abort(502));
    };

    Ok(vec![
        ("items[0][id]", item.id.clone()),
        ("items[0][price_data][product]", offer.product.to_string()),
        ("items[0][price_data][currency]", offer.currency.to_string()),
        ("items[0][price_data][unit_amount]", offer.price.to_string()),
        ("items[0][price_data][recurring][interval]", "month".to_string()),
    ])
}

/// The fields that write on a subscription which tier the reader has and which one follows.
/// Stripe forgets a field that is sent empty.
fn tiers_written(tier_id: u64, next: Option<Next>) -> Form {
    let text = |number: Option<String>| number.unwrap_or_default();

    vec![
        ("metadata[tier_id]", tier_id.to_string()),
        (
            "metadata[next_tier_id]",
            text(next.as_ref().map(|next| next.tier_id.to_string())),
        ),
        (
            "metadata[next_tier_from]",
            text(next.as_ref().map(|next| next.from.to_string())),
        ),
        (
            "metadata[tier_price]",
            text(next.as_ref().map(|next| next.kept_price.to_string())),
        ),
    ]
}

async fn change(subscription: &Subscription, form: Form) -> laravel::Result<Subscription> {
    let subscription = api()?
        .post(format!("/subscriptions/{}", subscription.id))
        .form(form)
        .ensure_successful()
        .await?
        .json()?;

    Ok(subscription)
}

/// Ends a subscription at once. Nothing more is charged for it and nothing is paid back.
pub async fn end_subscription(id: &str) -> laravel::Result<Subscription> {
    let response = api()?.delete(format!("/subscriptions/{id}")).await?;

    // Stripe refuses to end a subscription twice, but still knows one that has ended.
    if response.status() == 404 {
        return subscription(id).await;
    }

    Ok(response.ensure_successful()?.json()?)
}

/// Lets a subscription end when the paid month is over, or lets it go on after all.
pub async fn stop_at_period_end(subscription: &str, stop: bool) -> laravel::Result<Subscription> {
    let subscription = api()?
        .post(format!("/subscriptions/{subscription}"))
        .form([("cancel_at_period_end", stop.to_string())])
        .ensure_successful()
        .await?
        .json()?;

    Ok(subscription)
}

/// The checkout with this id, with its subscription. Stripe does not know every id a visitor can make up.
pub async fn checkout_session(id: &str) -> laravel::Result<Option<CheckoutSession>> {
    let well_formed = id.starts_with("cs_")
        && id
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '_');

    if !well_formed {
        return Ok(None);
    }

    let response = api()?
        .get(format!("/checkout/sessions/{id}"))
        .query([("expand[]", "subscription"), ("expand[]", "setup_intent")])
        .await?;

    if response.status() == 404 {
        return Ok(None);
    }

    Ok(Some(response.ensure_successful()?.json()?))
}

/// Starts a checkout, shown inside a page of the site, that saves a new way to pay and charges nothing.
/// Gives back the secret the page needs to show it.
pub async fn start_payment_method_checkout(
    customer: &str,
    currency: &str,
    return_url: &str,
) -> laravel::Result<Option<String>> {
    let started: Started = api()?
        .post("/checkout/sessions")
        .form([
            ("mode", "setup"),
            ("ui_mode", "embedded_page"),
            ("customer", customer),
            ("currency", currency),
            ("return_url", return_url),
        ])
        .ensure_successful()
        .await?
        .json()?;

    Ok(started.client_secret)
}

/// The ways to pay that Stripe keeps for a customer.
pub async fn payment_methods(customer: &str) -> laravel::Result<Vec<PaymentMethod>> {
    let list: List<PaymentMethod> = api()?
        .get(format!("/customers/{customer}/payment_methods"))
        .query([("limit", "100")])
        .ensure_successful()
        .await?
        .json()?;

    Ok(list.data)
}

/// Makes a way to pay the one that new payments of a customer use.
pub async fn pay_with(customer: &str, payment_method: &str) -> laravel::Result<()> {
    api()?
        .post(format!("/customers/{customer}"))
        .form([("invoice_settings[default_payment_method]", payment_method)])
        .ensure_successful()
        .await?;

    Ok(())
}

/// A subscription that was paid for in a checkout holds on to the way it was paid then,
/// so each one has to be told about a new way to pay.
pub async fn pay_subscription_with(subscription: &str, payment_method: &str) -> laravel::Result<Subscription> {
    let subscription = api()?
        .post(format!("/subscriptions/{subscription}"))
        .form([("default_payment_method", payment_method)])
        .ensure_successful()
        .await?
        .json()?;

    Ok(subscription)
}

/// Tries to collect an invoice now. Says whether it is paid.
pub async fn pay_invoice(invoice: &str) -> laravel::Result<bool> {
    let response = api()?.post(format!("/invoices/{invoice}/pay")).await?;

    // The payment was refused, or the invoice is not one that can still be paid.
    if response.status() == 402 || response.status() == 400 {
        return Ok(false);
    }

    response.ensure_successful()?;

    Ok(true)
}

pub async fn forget_payment_method(payment_method: &str) -> laravel::Result<()> {
    api()?
        .post(format!("/payment_methods/{payment_method}/detach"))
        .ensure_successful()
        .await?;

    Ok(())
}

pub async fn invoice(id: &str) -> laravel::Result<Option<Invoice>> {
    let response = api()?.get(format!("/invoices/{id}")).await?;

    if response.status() == 404 {
        return Ok(None);
    }

    Ok(Some(response.ensure_successful()?.json()?))
}

/// Starts a checkout that is shown inside a page of the site, for a donation that is paid once.
/// Who gives, to whom and with which message is written on the checkout, so nothing is kept here until it is paid.
pub async fn start_donation_checkout(donation: &NewDonation<'_>) -> laravel::Result<CheckoutSession> {
    let mut form = one_payment(
        format!("Donation to {}", donation.writer.pen_name),
        donation.amount,
        donation.currency,
        donation.return_url,
        // Stripe asks someone who is not logged in for their email address.
        donation.giver,
    );

    form.push(("submit_type", "donate".to_string()));
    form.push(("metadata[purpose]", "donation".to_string()));
    form.push(("metadata[writer_id]", donation.writer.id.to_string()));

    if let Some(name) = donation.name {
        form.push(("metadata[name]", name.to_string()));
    }
    if let Some(message) = donation.message {
        form.push(("metadata[message]", message.to_string()));
    }

    start_checkout(form).await
}

/// Starts a checkout, shown inside a page of the site, for a contribution that is paid once.
/// The goals are not named, because money that a goal has no room for goes on to the next one.
pub async fn start_contribution_checkout(contribution: &NewContribution<'_>) -> laravel::Result<CheckoutSession> {
    let mut form = one_payment(
        format!("Chapter goals of {}", contribution.story.title),
        contribution.amount,
        contribution.currency,
        contribution.return_url,
        // Stripe asks someone who is not logged in for their email address.
        contribution.giver,
    );

    form.push(("metadata[purpose]", "contribution".to_string()));
    form.push(("metadata[story_id]", contribution.story.id.to_string()));

    if let Some(name) = contribution.name {
        form.push(("metadata[name]", name.to_string()));
    }

    start_checkout(form).await
}

/// Starts a checkout, shown inside a page of the site, for a chapter, a whole story or a book that is paid once.
pub async fn start_purchase_checkout(purchase: &NewPurchase<'_>) -> laravel::Result<CheckoutSession> {
    let name = match (purchase.book, purchase.chapter) {
        (Some(book), _) => format!("{} (EPUB book)", book.title),
        (None, Some(chapter)) => format!("{}: {}", purchase.story.title, chapter.title),
        (None, None) => format!("{}, every chapter", purchase.story.title),
    };
    let mut form = one_payment(
        name,
        purchase.amount,
        purchase.currency,
        purchase.return_url,
        Some(purchase.buyer),
    );

    form.push(("metadata[purpose]", "purchase".to_string()));
    form.push(("metadata[story_id]", purchase.story.id.to_string()));

    if let Some(chapter) = purchase.chapter {
        form.push(("metadata[chapter_id]", chapter.id.to_string()));
    }
    if let Some(book) = purchase.book {
        form.push(("metadata[book_id]", book.id.to_string()));
    }

    start_checkout(form).await
}

/// What Stripe needs to know about a checkout for one thing that is paid once.
fn one_payment(name: String, amount: u32, currency: &str, return_url: &str, payer: Option<&User>) -> Form {
    let mut form: Form = vec![
        ("mode", "payment".to_string()),
        ("ui_mode", "embedded_page".to_string()),
        ("return_url", return_url.to_string()),
        // The amount is paid as it is shown on the site, in the currency of the site.
        ("adaptive_pricing[enabled]", "false".to_string()),
        ("line_items[0][quantity]", "1".to_string()),
        ("line_items[0][price_data][currency]", currency.to_string()),
        ("line_items[0][price_data][unit_amount]", amount.to_string()),
        ("line_items[0][price_data][product_data][name]", name),
    ];

    if let Some(payer) = payer {
        form.push(("metadata[user_id]", payer.id.to_string()));

        match &payer.stripe_customer_id {
            Some(customer) => form.push(("customer", customer.clone())),
            None => form.push(("customer_email", payer.email.clone())),
        }
    }

    form
}

async fn start_checkout(form: Form) -> laravel::Result<CheckoutSession> {
    let checkout = api()?
        .post("/checkout/sessions")
        .form(form)
        .ensure_successful()
        .await?
        .json()?;

    Ok(checkout)
}

#[derive(Deserialize)]
struct PaymentIntent {
    latest_charge: Option<Charge>,
}

#[derive(Deserialize)]
struct Charge {
    receipt_url: Option<String>,
}

/// The page Stripe keeps with the receipt of a payment that has no invoice.
pub async fn receipt_url(payment_intent: &str) -> laravel::Result<Option<String>> {
    let response = api()?
        .get(format!("/payment_intents/{payment_intent}"))
        .query([("expand[]", "latest_charge")])
        .await?;

    if response.status() == 404 {
        return Ok(None);
    }

    let intent: PaymentIntent = response.ensure_successful()?.json()?;

    Ok(intent.latest_charge.and_then(|charge| charge.receipt_url))
}

/// Money that Stripe gives back to the person who paid.
#[derive(Deserialize)]
pub struct Refund {
    pub id: String,
    pub amount: u32,
    pub currency: String,
    /// `succeeded` when the money goes back and `pending` while a bank is still busy with it.
    /// Anything else means that nothing goes back.
    pub status: Option<String>,
    pub created: i64,
    /// Stripe's id of the payment that is given back.
    #[serde(default)]
    pub payment_intent: Option<String>,
    #[serde(default)]
    pub metadata: RefundMetadata,
}

/// What this site wrote on a refund for a goal that was cancelled: the goal, and the share of
/// a contribution that goes back.
#[derive(Default, Deserialize)]
pub struct RefundMetadata {
    pub goal_id: Option<String>,
    pub share_id: Option<String>,
}

impl RefundMetadata {
    /// The goal and the share this refund is for, when it is for a cancelled goal.
    pub fn share_of_goal(&self) -> Option<(u64, u64)> {
        let goal = self.goal_id.as_deref()?.parse().ok()?;
        let share = self.share_id.as_deref()?.parse().ok()?;

        Some((goal, share))
    }
}

impl Refund {
    /// A refund that a bank is still busy with is counted too, because it nearly always arrives.
    pub fn goes_through(&self) -> bool {
        matches!(self.status.as_deref(), Some("succeeded" | "pending"))
    }
}

#[derive(Deserialize)]
struct InvoicePayment {
    invoice: String,
    #[serde(default)]
    payment: PaidWith,
}

#[derive(Default, Deserialize)]
struct PaidWith {
    payment_intent: Option<String>,
}

/// The id of the invoice that a payment paid, when it paid one.
pub async fn invoice_paid_with(payment_intent: &str) -> laravel::Result<Option<String>> {
    let list: List<InvoicePayment> = api()?
        .get("/invoice_payments")
        .query([
            ("payment[type]", "payment_intent"),
            ("payment[payment_intent]", payment_intent),
            ("status", "paid"),
        ])
        .ensure_successful()
        .await?
        .json()?;

    Ok(list.data.into_iter().next().map(|payment| payment.invoice))
}

/// Stripe's id of the payment that paid an invoice, when one did.
pub async fn payment_of_invoice(invoice: &str) -> laravel::Result<Option<String>> {
    let list: List<InvoicePayment> = api()?
        .get("/invoice_payments")
        .query([("invoice", invoice), ("status", "paid")])
        .ensure_successful()
        .await?
        .json()?;

    Ok(list
        .data
        .into_iter()
        .next()
        .and_then(|payment| payment.payment.payment_intent))
}

/// Gives back what is left of a payment, and writes on the refund who on the site gave it.
/// Gives nothing when Stripe refuses, as it does for a payment that went back before.
pub async fn refund(payment_intent: &str, by: &User) -> laravel::Result<Option<Refund>> {
    let response = api()?
        .post("/refunds")
        .form([
            ("payment_intent", payment_intent.to_string()),
            ("metadata[user_id]", by.id.to_string()),
        ])
        .await?;

    if response.status() == 400 {
        return Ok(None);
    }

    Ok(Some(response.ensure_successful()?.json()?))
}

/// Gives back the part of a payment that counted for a goal the writer cancelled.
/// Asking again for the same share gives the same refund, so nothing goes back twice.
/// Gives nothing when Stripe refuses, as it does for a payment that went back before.
pub async fn refund_share(payment_intent: &str, amount: u32, share: &Share) -> laravel::Result<Option<Refund>> {
    let response = api()?
        .header("Idempotency-Key", format!("{payment_intent}-share-{}", share.id))
        .post("/refunds")
        .form([
            ("payment_intent", payment_intent.to_string()),
            ("amount", amount.to_string()),
            ("metadata[goal_id]", share.goal_id.to_string()),
            ("metadata[share_id]", share.id.to_string()),
        ])
        .await?;

    if response.status() == 400 {
        return Ok(None);
    }

    Ok(Some(response.ensure_successful()?.json()?))
}

/// Every refund Stripe has of a payment.
pub async fn refunds_of(payment_intent: &str) -> laravel::Result<Vec<Refund>> {
    let list: List<Refund> = api()?
        .get("/refunds")
        .query([("payment_intent", payment_intent), ("limit", "100")])
        .ensure_successful()
        .await?
        .json()?;

    Ok(list.data)
}
