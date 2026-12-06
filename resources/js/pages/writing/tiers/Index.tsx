import { Link } from '@inertiajs/react';

import AppLayout from '../../../layouts/AppLayout';
import { formatMoney } from '../../../lib/money';
import { formatPoints } from '../../../lib/points';

interface Props {
    tiers: {
        id: number;
        name: string;
        description: string | null;
        price: number | null;
        currency: string | null;
        points: number;
    }[];
}

export default function Index({ tiers }: Props) {
    return (
        <AppLayout>
            <div className="flex items-center justify-between gap-6">
                <h1 className="text-3xl font-semibold tracking-tight">Tiers</h1>
                <Link
                    href="/writing/tiers/create"
                    className="rounded-md bg-zinc-900 px-4 py-2 text-sm font-medium text-white outline-offset-2 hover:bg-zinc-700 focus-visible:outline-2 focus-visible:outline-zinc-900"
                >
                    New tier
                </Link>
            </div>
            <p className="max-w-xl text-zinc-600">
                Tiers are the levels of support you offer to readers. They are listed from the lowest to the highest,
                and a higher tier can read everything a lower tier can.
            </p>
            {tiers.length === 0 ? (
                <p className="text-zinc-600">You have no tiers yet.</p>
            ) : (
                <ol className="divide-y divide-zinc-200 rounded-lg border border-zinc-200 bg-white">
                    {tiers.map((tier) => (
                        <li key={tier.id} className="flex flex-col px-4 py-3">
                            <Link
                                href={`/writing/tiers/${tier.id}/edit`}
                                className="self-start font-medium underline-offset-4 hover:underline"
                            >
                                {tier.name}
                            </Link>
                            <span className="text-sm text-zinc-600">
                                {tier.price !== null && tier.currency
                                    ? `${formatMoney(tier.price, tier.currency)} per month`
                                    : 'Only given by hand'}
                                {tier.points > 0 && `, with ${formatPoints(tier.points)} for every paid month`}
                            </span>
                            {tier.description && <span className="text-sm text-zinc-600">{tier.description}</span>}
                        </li>
                    ))}
                </ol>
            )}
        </AppLayout>
    );
}
