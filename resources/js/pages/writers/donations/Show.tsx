import { Link } from '@inertiajs/react';

import EmbeddedCheckout from '../../../components/EmbeddedCheckout';
import AppLayout from '../../../layouts/AppLayout';
import { formatMoney } from '../../../lib/money';

interface Props {
    writer: { pen_name: string; slug: string };
    amount: number;
    currency: string;
    stripe_key: string;
    client_secret: string;
}

export default function Show({ writer, amount, currency, stripe_key: stripeKey, client_secret: clientSecret }: Props) {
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
                <h1 className="text-3xl font-semibold tracking-tight">Donate to {writer.pen_name}</h1>
                <p className="text-zinc-700">
                    You give {formatMoney(amount, currency)} once.{' '}
                    <Link
                        href={`/writers/${writer.slug}/donations/create`}
                        className="underline underline-offset-4 hover:text-zinc-900"
                    >
                        Choose another amount
                    </Link>
                </p>
            </header>
            <EmbeddedCheckout stripeKey={stripeKey} clientSecret={clientSecret} />
        </AppLayout>
    );
}
