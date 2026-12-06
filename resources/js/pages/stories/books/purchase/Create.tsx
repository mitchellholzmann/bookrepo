import { Link } from '@inertiajs/react';

import EmbeddedCheckout from '../../../../components/EmbeddedCheckout';
import AppLayout from '../../../../layouts/AppLayout';
import { formatMoney } from '../../../../lib/money';

interface Props {
    story: { title: string; slug: string };
    book: { id: number; title: string };
    price: number;
    currency: string;
    stripe_key: string;
    client_secret: string;
}

export default function Create({
    story,
    book,
    price,
    currency,
    stripe_key: stripeKey,
    client_secret: clientSecret,
}: Props) {
    return (
        <AppLayout>
            <p className="text-sm">
                <Link
                    href={`/stories/${story.slug}/books/${book.id}`}
                    className="text-zinc-600 underline underline-offset-4 hover:text-zinc-900"
                >
                    {book.title}
                </Link>
            </p>
            <header className="flex flex-col gap-2">
                <h1 className="text-3xl font-semibold tracking-tight">Buy {book.title}</h1>
                <p className="max-w-xl text-zinc-700">
                    You pay {formatMoney(price, currency)} once. The book is an EPUB file for an e-reader or a reading
                    app, which you can download as often as you like. The chapters in it are yours to read on this site
                    as well.
                </p>
            </header>
            <EmbeddedCheckout stripeKey={stripeKey} clientSecret={clientSecret} />
        </AppLayout>
    );
}
