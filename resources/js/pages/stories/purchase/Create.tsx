import { Link } from '@inertiajs/react';

import EmbeddedCheckout from '../../../components/EmbeddedCheckout';
import AppLayout from '../../../layouts/AppLayout';
import { formatMoney } from '../../../lib/money';

interface Props {
    story: { title: string; slug: string };
    price: number;
    currency: string;
    stripe_key: string;
    client_secret: string;
}

export default function Create({ story, price, currency, stripe_key: stripeKey, client_secret: clientSecret }: Props) {
    return (
        <AppLayout>
            <p className="text-sm">
                <Link
                    href={`/stories/${story.slug}`}
                    className="text-zinc-600 underline underline-offset-4 hover:text-zinc-900"
                >
                    {story.title}
                </Link>
            </p>
            <header className="flex flex-col gap-2">
                <h1 className="text-3xl font-semibold tracking-tight">Buy {story.title}</h1>
                <p className="max-w-xl text-zinc-700">
                    You pay {formatMoney(price, currency)} once and read every chapter as soon as it is out, also the
                    chapters that are still to come. Chapters that are kept for a tier are not part of it.
                </p>
            </header>
            <EmbeddedCheckout stripeKey={stripeKey} clientSecret={clientSecret} />
        </AppLayout>
    );
}
