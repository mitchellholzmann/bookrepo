import { Link } from '@inertiajs/react';

import EmbeddedCheckout from '../../../components/EmbeddedCheckout';
import AppLayout from '../../../layouts/AppLayout';
import { formatMoney } from '../../../lib/money';
import { formatPoints } from '../../../lib/points';

interface Props {
    tier: {
        name: string;
        description: string | null;
        price: number;
        currency: string;
        points: number;
    };
    writer: {
        pen_name: string;
        slug: string;
    };
    stripe_key: string;
    client_secret: string;
}

export default function Create({ tier, writer, stripe_key: stripeKey, client_secret: clientSecret }: Props) {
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
                {tier.points > 0 && (
                    <p className="text-zinc-600">
                        Every month you pay for brings you {formatPoints(tier.points)} to put into the chapter goals of{' '}
                        {writer.pen_name}.
                    </p>
                )}
            </header>
            <EmbeddedCheckout stripeKey={stripeKey} clientSecret={clientSecret} />
        </AppLayout>
    );
}
