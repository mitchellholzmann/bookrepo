use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;

use crate::models::{Goal, PointChange, PointEntry, User, Writer};

/// The points a reader has with one writer.
#[derive(Serialize)]
struct Account {
    pen_name: String,
    slug: Option<String>,
    /// What the reader can use now.
    balance: u32,
    /// The points that run out first, and when.
    expiring: Option<Expiring>,
    /// How the points came and went, newest first.
    lines: Vec<Line>,
    #[serde(skip)]
    writer_id: u64,
}

#[derive(Serialize)]
struct Expiring {
    points: u32,
    at: Timestamp,
}

/// What happened to points: what an entry says, or that points ran out before they were used.
#[derive(Serialize)]
#[serde(untagged)]
enum Happened {
    Entry(PointChange),
    Expired(&'static str),
}

#[derive(Serialize)]
struct Line {
    kind: Happened,
    amount: i64,
    at: Timestamp,
    /// When points that came in run out, as long as some of them are left.
    use_before: Option<Timestamp>,
    /// The goal the points went into or came back from, and the story it is of.
    goal: Option<String>,
    story: Option<String>,
}

impl Account {
    fn of(writer: &Writer) -> Self {
        Self {
            pen_name: writer.pen_name.clone(),
            slug: writer.slug.clone(),
            balance: 0,
            expiring: None,
            lines: Vec::new(),
            writer_id: writer.id,
        }
    }

    fn add(&mut self, entry: &PointEntry) {
        let usable = entry.usable();

        self.lines.push(Line {
            kind: Happened::Entry(entry.kind),
            amount: entry.amount.into(),
            at: entry.created_at,
            use_before: entry.expires_at.filter(|_| usable > 0),
            goal: entry.goal.as_ref().map(|goal| goal.title.clone()),
            story: entry.goal.as_ref().map(|goal| goal.story.title.clone()),
        });

        if let Some(at) = entry.expires_at.filter(|_| usable > 0) {
            self.balance += usable;

            match &mut self.expiring {
                Some(first) if first.at == at => first.points += usable,
                Some(first) if first.at < at => {}
                first => *first = Some(Expiring { points: usable, at }),
            }
        } else if let Some(at) = entry.expires_at.filter(|_| entry.remaining > 0) {
            self.lines.push(Line {
                kind: Happened::Expired("expired"),
                amount: -i64::from(entry.remaining),
                at,
                use_before: None,
                goal: None,
                story: None,
            });
        }
    }
}

/// The points of a reader with each writer, and how they came and went.
pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let entries = PointEntry::query()
        .filter(PointEntry::user_id.eq(user.id))
        .with((PointEntry::writer, PointEntry::goal.with(Goal::story)))
        .order_by(PointEntry::id.desc())
        .get()
        .await?;
    let mut accounts: Vec<Account> = Vec::new();

    for entry in &entries {
        let account = match accounts.iter().position(|account| account.writer_id == entry.writer_id) {
            Some(known) => &mut accounts[known],
            None => {
                accounts.push(Account::of(&entry.writer));
                accounts.last_mut().expect("just added")
            }
        };

        account.add(entry);
    }

    for account in &mut accounts {
        account.lines.sort_by_key(|line| std::cmp::Reverse(line.at));
    }

    head::merge(Head::new().title("Your points"));

    Ok(inertia::render("points/Index", props! { writers => accounts }))
}
