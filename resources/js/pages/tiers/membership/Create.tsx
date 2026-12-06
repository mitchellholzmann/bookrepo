import { Link } from '@inertiajs/react';
import { loadStripe } from '@stripe/stripe-js';
import { useEffect, useRef, useState } from 'react';

import AppLayout from '../../../layouts/AppLayout';
import { formatMoney } from '../../../lib/money';

interface Props {
    tier: {
        name: string;
        description: string | null;
        price: number;
        currency: string;
    };
    writer: {
        pen_name: string;
        slug: string;
    };
    stripe_key: string;
    client_secret: string;
}

export default function Create({ tier, writer, stripe_key: stripeKey, client_secret: clientSecret }: Props) {
    const form = useRef<HTMLDivElement>(null);
    const [failed, setFailed] = useState(false);

    useEffect(() => {
        let gone = false;
        let checkout: { destroy(): void } | undefined;

        // Stripe draws its own payment form into the page. The card details never reach this site.
        loadStripe(stripeKey)
            .then((stripe) => stripe?.createEmbeddedCheckoutPage({ clientSecret }))
            .then((created) => {
                if (!created) {
                    setFailed(true);
                } else if (gone || !form.current) {
                    created.destroy();
                } else {
                    checkout = created;
                    created.mount(form.current);
                }
            })
            .catch(() => setFailed(true));

        return () => {
            gone = true;
            checkout?.destroy();
        };
    }, [stripeKey, clientSecret]);

    return (
        <AppLayout>
            <p className="text-sm">
                <Link
                    href={`/writers/${writer.slug}`}
                    className="text-zinc-600 underline underline-offset-4 hover:text-zinc-900"
                >
                    {writer.pen_name}
                </Link>
            </p>
            <header className="flex flex-col gap-2">
                <h1 className="text-3xl font-semibold tracking-tight">Become a member</h1>
                <p className="text-zinc-700">
                    The tier {tier.name} of {writer.pen_name}, for {formatMoney(tier.price, tier.currency)} per month.
                </p>
                {tier.description && <p className="whitespace-pre-line text-zinc-600">{tier.description}</p>}
            </header>
            {failed && (
                <p role="alert" className="rounded-lg border border-red-200 bg-red-50 p-4 text-red-800">
                    The payment form could not be loaded. Load this page again to try once more.
                </p>
            )}
            <div ref={form} className="overflow-hidden rounded-lg border border-zinc-200 bg-white" />
        </AppLayout>
    );
}
