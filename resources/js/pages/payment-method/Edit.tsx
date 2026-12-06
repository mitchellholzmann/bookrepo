import { Link } from '@inertiajs/react';

import EmbeddedCheckout from '../../components/EmbeddedCheckout';
import AppLayout from '../../layouts/AppLayout';

interface PaymentMethod {
    /** The kind Stripe gives it, such as `card` or `sepa_debit`. */
    kind: string;
    card: { brand: string; last4: string; exp_month: number; exp_year: number } | null;
}

interface Props {
    stripe_key: string;
    client_secret: string;
    /** The ways to pay that are kept for the reader now. */
    payment_methods: PaymentMethod[];
}

function capitalized(text: string) {
    const words = text.replaceAll('_', ' ');

    return words.charAt(0).toUpperCase() + words.slice(1);
}

function described(method: PaymentMethod) {
    if (!method.card) {
        return capitalized(method.kind);
    }

    const month = String(method.card.exp_month).padStart(2, '0');

    return `${capitalized(method.card.brand)} ending in ${method.card.last4}, valid until ${month}/${method.card.exp_year}`;
}

export default function Edit({ stripe_key: stripeKey, client_secret: clientSecret, payment_methods: saved }: Props) {
    return (
        <AppLayout>
            <p className="text-sm">
                <Link href="/support" className="text-zinc-600 underline underline-offset-4 hover:text-zinc-900">
                    Your support
                </Link>
            </p>
            <header className="flex flex-col gap-2">
                <h1 className="text-3xl font-semibold tracking-tight">Change your payment method</h1>
                <p className="max-w-xl text-zinc-700">
                    Give a new card or another way to pay. Nothing is charged now. All your memberships are paid with it
                    from the next payment on, and what was saved before is removed.
                </p>
                {saved.length > 0 && <p className="text-zinc-600">Saved now: {saved.map(described).join('; ')}.</p>}
            </header>
            <EmbeddedCheckout stripeKey={stripeKey} clientSecret={clientSecret} />
        </AppLayout>
    );
}
