import { Link } from '@inertiajs/react';

import EmbeddedCheckout from '../../../../components/EmbeddedCheckout';
import AppLayout from '../../../../layouts/AppLayout';
import { formatMoney } from '../../../../lib/money';

interface Props {
    story: { title: string; slug: string };
    chapter: { id: number; number: number; title: string };
    price: number;
    currency: string;
    stripe_key: string;
    client_secret: string;
}

export default function Create({
    story,
    chapter,
    price,
    currency,
    stripe_key: stripeKey,
    client_secret: clientSecret,
}: Props) {
    return (
        <AppLayout>
            <p className="text-sm">
                <Link
                    href={`/stories/${story.slug}/chapters/${chapter.id}`}
                    className="text-zinc-600 underline underline-offset-4 hover:text-zinc-900"
                >
                    Back to the chapter
                </Link>
            </p>
            <header className="flex flex-col gap-2">
                <p className="text-sm text-zinc-600">
                    {story.title}, chapter {chapter.number}
                </p>
                <h1 className="text-3xl font-semibold tracking-tight">Buy {chapter.title}</h1>
                <p className="max-w-xl text-zinc-700">
                    You pay {formatMoney(price, currency)} once and read this chapter now. It stays yours to read.
                </p>
            </header>
            <EmbeddedCheckout stripeKey={stripeKey} clientSecret={clientSecret} />
        </AppLayout>
    );
}
