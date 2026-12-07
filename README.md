# Bookrepo

> [!NOTE]
> This is a test project and my first try at building something with Laravel for Rust. I am learning the framework as I go, so expect rough edges, unfinished parts and changes that break things. It is not ready to run a real site on.

Bookrepo is a website for writers. A writer publishes stories chapter by chapter, next to blog posts, and readers can support them with money.

You run it yourself. One installation serves one writer or one group of writers, on its own domain and with its own database. There is no hosted version.

## Where it stands

It is early days. There are accounts, a public writer profile, a writing side for stories and blog posts, and pages to read a story and the blog. A writer can give readers early access by hand, and readers can become a paying member of a tier through Stripe, give a writer money once, buy a closed chapter or a whole story, or buy a story as an EPUB book.

What works today:

- Signing up, logging in and out, verifying an email address and resetting a forgotten password
- Admin and writer roles
- A writer profile with a pen name, a bio and an avatar, shown on its own public page
- A home page that presents the site's writer, their stories and their newest blog posts
- Stories with a cover, and chapters that are written in an editor and can be put in another order
- Chapters as a draft, scheduled for a time, or published
- Blog posts, with the same editor and the same three states
- Public pages for a story and for each chapter that is out, with links to the previous and the next chapter
- A public blog with a page for each post that is out
- Following a story, with a page that lists the stories a reader follows
- An email to the followers of a story when new chapters open to them, with a link to stop following
- Tiers that a writer sets up, with a monthly price, and a page to give a reader a tier by hand
- Memberships: a reader pays for a tier every month through Stripe, in a payment form inside the site
- A closed chapter or post links to the tier that opens it, with what a month costs
- A page where a reader sees their memberships, stops one, or lets a stopped one go on
- Changing a membership to another tier: a higher one counts at once, a lower one when the paid month is over
- Changing the card or other payment method that the memberships of a reader are paid with
- A page with what a reader has paid, with a receipt for every payment, and an email with that receipt after each payment
- An email to a reader when the payment for a membership fails, with a link to change the payment method
- An email to a reader when a membership ends, which says why it ended
- Donations: anyone can give a writer an amount of their choice once, with or without an account, and gets a receipt by email
- A page where a writer reads the donations they received and the messages that came with them, and an email to the writer when a donation comes in
- A page where a writer sees every payment that was for them, and one where an admin sees every payment on the site
- Refunds: an admin gives any payment back from the site, and a writer the payments that were for them
- Refunds that are given at Stripe are followed too. Either way the reader sees the refund among their payments and gets an email, a refunded purchase is taken back, and a membership ends when the payment for its running month is refunded
- Early access: a story can open each chapter some days after it came out, or keep its newest chapters closed, and readers with a tier read sooner
- Chapters that are open to everyone from the start, or kept for readers with a tier
- Buying without a tier: a writer sets a price for one closed chapter and one for the whole story, and a reader who pays through Stripe reads it for good
- Blog posts that are kept for readers with a tier
- A queue of chapter goals that a writer sets up for a story, each with an amount and a smallest contribution
- Contributions: anyone can give to the first goal of a story that is not reached yet, with or without an account. What comes in above the amount of a goal goes to the next one, and a contribution that is refunded no longer counts. The page of the story shows how far the goal is and keeps that up to date by itself
- A goal that is reached shows on the page of the story as in progress until its chapter is out. The writer says which chapter came from it, and that chapter thanks the readers who gave, unless they gave without a name
- Cancelling a chapter goal: what readers gave for it goes back to them, with an email that says why, and the next goal in the queue takes over
- Points: a writer can let a tier come with points for every month a member pays for. A reader sees on a page how many points they have with a writer and when these run out, which is three months after they came
- Points in chapter goals: a reader puts points into the goal of a story that collects, where one point fills 1.00. The writer sees which part of a goal came as points, since that part brings in no money. When a goal is cancelled the points go back to the reader, with an email and three months to use them again
- Books: a writer sells a story, or a run of its chapters, as an EPUB file for a price of their own. The book has its own title and cover, and its file is made from the chapters that are out, unless the writer uploads a file they made themselves
- Buying a book: a reader pays once through Stripe and downloads the book from a page with their books as often as they like, always as it is now. The chapters in the book are theirs to read on the site as well
- A page for each book that is on sale, and a list of books on the pages of the story and the writer
- A `setup` command that creates the first admin and the first writer
- Sending email over SMTP or through Resend

What I want to add, roughly in this order:

- Reading preferences and feeds
- Importing from Word
- Linking a membership on Patreon or a similar platform to an account here
- Discord roles for supporters

Nothing in the second list exists yet, and the list may change.

## Built with

- [Laravel for Rust](https://laravel.com/rust/docs) on the server
- MySQL as the database
- [Inertia](https://inertiajs.com) with React and TypeScript for the pages
- [Tailwind CSS](https://tailwindcss.com) for styling

## Installing

See [INSTALL.md](INSTALL.md) for how to build, configure and run your own installation, and how to upgrade it.

## Developing

You need [Rust](https://rustup.rs) 1.99 or newer, [Node.js](https://nodejs.org) 22.18, 24.11 or newer, and MySQL 9 running on your machine.

Get the source and copy the example settings:

```shell
git clone https://github.com/mitchellholzmann/bookrepo.git
cd bookrepo
cp .env.example .env
```

The example settings expect MySQL at `127.0.0.1` with the user `root` and no password. Change `DATABASE_URL` in `.env` if yours is different. Then:

```shell
cargo run -- key:generate
cargo run -- migrate
cargo run -- db:seed
npm install
npm run dev
```

`npm run dev` starts the website, the queue worker, the scheduler and the asset server together, and restarts them when the code changes. The site is at `http://localhost:8000`.

`db:seed` creates one account that is both admin and writer, so there is something to look at. Its email address is in `database/seeders/mod.rs` and its password in the user factory in `src/models/user.rs`.

Emails are written to the log unless you change `MAIL_MAILER`. The install guide explains how to catch them in a tool such as Mailpit and read them in your browser.

### Checks

Run these before you send a change. The same checks run on every pull request.

```shell
cargo fmt
cargo clippy --all-targets
cargo test
npm run types:check
npm run check
```

The tests need the MySQL server from `DATABASE_URL`. Each test works on its own copy of the database, so your development data is left alone.

## Contributing

This is a personal test project, so I may be slow to answer. Bug reports and ideas are welcome as issues.

If you send a pull request, sign off your commits with `git commit -s`. With that line you state that you wrote the change, or otherwise have the right to submit it, under the project's license.

## License

Copyright (C) 2026 Mitchell Holzmann

This program is free software: you can redistribute it and/or modify it under the terms of the GNU Affero General Public License as published by the Free Software Foundation, either version 3 of the License, or (at your option) any later version.

This program is distributed in the hope that it will be useful, but WITHOUT ANY WARRANTY; without even the implied warranty of MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the [GNU Affero General Public License](LICENSE) for more details.

It was started from the Laravel for Rust application skeleton, which is MIT-licensed. See [NOTICE.md](NOTICE.md).
