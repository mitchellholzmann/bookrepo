# Installing Bookrepo

Bookrepo is installed by building it from source. One installation serves one writer or one group of writers, on its own domain and with its own database.

This guide covers a first installation and upgrading an existing one.

## What you need

- [Rust](https://rustup.rs) 1.99 or newer
- [Node.js](https://nodejs.org) 22.18, 24.11 or newer, with npm
- MySQL 9 (Bookrepo is developed and tested against MySQL 9.4)
- Git
- A way to send email: a mail server you can reach over SMTP, or a [Resend](https://resend.com) account. You can start without either: emails are then written to the log instead of being sent.

## 1. Get the source

```shell
git clone https://github.com/mitchellholzmann/bookrepo.git
cd bookrepo
```

Run every command in this guide from this directory.

## 2. Build

```shell
cargo build --release
npm ci
npm run build
```

The first build takes a while. It produces the program `target/release/bookrepo` (`bookrepo.exe` on Windows) and the website's assets in `public/build`.

## 3. Configure

Copy the example settings and generate the key that protects sessions and other encrypted data:

```shell
cp .env.example .env
./target/release/bookrepo key:generate
```

Then open `.env` and set at least these:

| Setting | What to put there |
| --- | --- |
| `APP_NAME` | The name of your site, shown in the navigation and in emails |
| `APP_ENV` | `production` |
| `APP_DEBUG` | `false`. With `true`, error pages show technical details to every visitor |
| `APP_URL` | The address of your site, such as `https://example.com`. In production the site only answers requests for this host and its subdomains |
| `DATABASE_URL` | Where your database is, such as `mysql://user:password@127.0.0.1/bookrepo` |
| `MAIL_FROM_ADDRESS` | The address your site sends email from |

Keep `.env` private. It holds secrets and is not part of the repository.

### Email

Bookrepo emails people a link to verify their email address and to reset a forgotten password. `MAIL_MAILER` decides how those emails are sent.

While it is `log`, nothing is sent and each email is written to the log instead.

To send through a mail server, use `smtp` with the details your mail provider gives you:

```ini
MAIL_MAILER=smtp
MAIL_HOST=smtp.example.com
MAIL_PORT=587
MAIL_USERNAME=your-username
MAIL_PASSWORD=your-password
MAIL_ENCRYPTION=starttls
```

`MAIL_ENCRYPTION` says how the connection is protected:

| Value | Meaning | Port when `MAIL_PORT` is empty |
| --- | --- | --- |
| `starttls` | The connection starts in plain text and switches to TLS before anything is sent. Most providers expect this | 587 |
| `tls` | The connection uses TLS from the start | 465 |
| `none` | No protection at all | 25 |

Only use `none` for a mail server on the same machine, because the password and every email travel unprotected. Leave `MAIL_USERNAME` and `MAIL_PASSWORD` empty when the server asks for no login.

To send through Resend instead:

```ini
MAIL_MAILER=resend
RESEND_API_KEY=your-key
```

#### Trying out emails without sending them

A mail catcher such as [Mailpit](https://mailpit.axllent.org) accepts every email and shows it in your browser instead of delivering it. That is useful while you are setting up or developing. With Mailpit running on the same machine:

```ini
MAIL_MAILER=smtp
MAIL_HOST=127.0.0.1
MAIL_PORT=1025
MAIL_ENCRYPTION=none
```

The emails then appear at `http://localhost:8025`.

### Payments

Bookrepo takes payments through [Stripe](https://stripe.com). Without the settings below the site works as before, and nothing is for sale.

You need a Stripe account. Use a sandbox of that account first to try things out with test cards.

| Setting | What to put there |
| --- | --- |
| `CURRENCY` | The currency of the prices on your site, as a three-letter code such as `usd` or `eur`. Currencies without cents, such as the yen, are not supported yet |
| `STRIPE_KEY` | The publishable key of your Stripe account. It starts with `pk_` |
| `STRIPE_SECRET` | The secret key. It starts with `sk_`. Never share it |
| `STRIPE_WEBHOOK_SECRET` | The signing secret of the webhook endpoint below. It starts with `whsec_` |

Stripe tells your site about payments by calling it. In the Stripe dashboard, add a webhook endpoint with the address `https://example.com/api/stripe/webhook`, with your own domain, and let it send these events:

- `customer.subscription.created`
- `customer.subscription.updated`
- `customer.subscription.deleted`
- `invoice.paid`
- `checkout.session.completed`
- `checkout.session.async_payment_succeeded`
- `refund.created`
- `refund.updated`

Choose the API version `2026-11-18.endive` for the endpoint when Stripe asks for one. Copy the signing secret that Stripe shows for the endpoint into `STRIPE_WEBHOOK_SECRET`.

The queue worker from step 6 handles these events, so it has to be running.

On your own machine Stripe cannot reach the site. The [Stripe CLI](https://docs.stripe.com/stripe-cli) can pass the events on instead. It prints the signing secret to use while it runs:

```shell
stripe listen --forward-to http://localhost:8000/api/stripe/webhook
```

### Behind a reverse proxy

If a web server such as nginx or Caddy sits in front of Bookrepo and handles HTTPS, tell Bookrepo to trust it. Otherwise links in emails start with `http://` and every visitor appears to come from the proxy's address.

```ini
TRUSTED_PROXIES=127.0.0.1
```

List the IP addresses or networks of your proxies, separated by commas. `*` trusts whichever proxy calls Bookrepo, which is fine when Bookrepo cannot be reached directly from the internet.

## 4. Create the database tables

```shell
./target/release/bookrepo migrate --force
```

This creates the database if it does not exist yet, so the database user needs permission to do that. If it has none, create an empty database yourself first.

Do not skip this step. Without the tables every page shows an error.

## 5. Create the first accounts

```shell
./target/release/bookrepo setup
```

The command asks for the name, email address and password of the admin. The admin is also made the writer, unless you answer that the writer is someone else, in which case it asks for that person's details too.

Last, it asks for the writer's pen name. That is the name readers see. The writer can change it later, together with the rest of their profile.

This writer is the one the home page shows.

Everyone else creates their own account on the site's sign-up page.

## 6. Run

Bookrepo needs three programs running at all times.

The website:

```shell
./target/release/bookrepo
```

It listens on `127.0.0.1:8000`. Set `SERVER_HOST` and `SERVER_PORT` in `.env` to change that.

The worker, which sends emails and does other work in the background:

```shell
./target/release/bookrepo queue:work
```

Without the worker no email goes out.

The scheduler, which looks every minute for work that is due, such as telling the followers of a story that a new chapter is out:

```shell
./target/release/bookrepo schedule:work
```

Without the scheduler followers get no email about new chapters.

Run all three under a process manager such as systemd, so they start with the machine and restart when they stop. Start them from the Bookrepo directory, because the website reads `public/`, `resources/` and `storage/` from there.

Your site answers at `/up` once it has started, which is useful for monitoring.

## Uploaded files

Avatars, covers and other uploads are kept in `storage/app/public` and served from `/storage`. A file that a writer uploads for a book is kept in `storage/app/private`. The site does not serve that directory: a reader who bought the book gets the file through the site. Include both directories in your backups, next to the database.

## Upgrading

```shell
git pull
cargo build --release
npm ci
npm run build
./target/release/bookrepo migrate --force
```

Then restart the website, the worker and the scheduler. Migrations only move forward, so a new version starts on the database of an older one.

Make a backup of your database and of `storage/app/public` and `storage/app/private` before upgrading.
