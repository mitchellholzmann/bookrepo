import { Form, Link } from '@inertiajs/react';
import { useState } from 'react';

import AppLayout from '../../../layouts/AppLayout';
import { formatDate } from '../../../lib/dates';
import { formatMoney } from '../../../lib/money';
import { formatPoints } from '../../../lib/points';

interface Tier {
    id: number;
    name: string;
    description: string | null;
    price: number | null;
    currency: string;
    points: number;
    /** The tier the reader has, the lower one they go to later, or one above or below theirs. */
    standing: 'current' | 'next' | 'higher' | 'lower';
}

interface Props {
    membership: { id: number; renews_at: string | null };
    writer: { pen_name: string; slug: string };
    tiers: Tier[];
}

const primaryButton =
    'cursor-pointer rounded-md bg-zinc-900 px-4 py-2 text-sm font-medium text-white outline-offset-2 hover:bg-zinc-700 focus-visible:outline-2 focus-visible:outline-zinc-900 disabled:opacity-60';

const quietButton =
    'cursor-pointer text-sm text-zinc-600 underline underline-offset-4 hover:text-zinc-900 disabled:opacity-60';

export default function Edit({ membership, writer, tiers }: Props) {
    const [confirming, setConfirming] = useState<number | null>(null);
    const action = `/memberships/${membership.id}/tier`;
    const monthEnd = membership.renews_at ? formatDate(membership.renews_at) : 'the end of the month you paid for';
    const changing = tiers.some((tier) => tier.standing === 'next');

    const choice = (tier: Tier) => {
        if (tier.standing === 'next') {
            return <span className="text-sm text-zinc-600">Yours from {monthEnd}</span>;
        }

        if (tier.standing === 'current' && !changing) {
            return <span className="text-sm text-zinc-600">Your tier</span>;
        }

        if (tier.standing === 'higher' && confirming !== tier.id) {
            return (
                <button type="button" onClick={() => setConfirming(tier.id)} className={primaryButton}>
                    Change to this tier
                    <span className="sr-only">: {tier.name}</span>
                </button>
            );
        }

        return (
            <Form action={action} method="put" className="flex flex-col items-end gap-2">
                {({ processing, errors }) => (
                    <>
                        <input type="hidden" name="tier_id" value={tier.id} />
                        {tier.standing === 'higher' && tier.price !== null && (
                            <p className="max-w-xs text-right text-sm text-zinc-700">
                                A new month starts today for {formatMoney(tier.price, tier.currency)}. What is left of
                                the month you already paid for is taken off this first payment.
                            </p>
                        )}
                        <div className="flex items-center gap-4">
                            {tier.standing === 'higher' && (
                                <button type="button" onClick={() => setConfirming(null)} className={quietButton}>
                                    Not now
                                </button>
                            )}
                            <button
                                type="submit"
                                disabled={processing}
                                className={tier.standing === 'higher' ? primaryButton : quietButton}
                            >
                                {tier.standing === 'higher' && 'Pay and change now'}
                                {tier.standing === 'lower' && `Change on ${monthEnd}`}
                                {tier.standing === 'current' && 'Keep this tier'}
                                <span className="sr-only">: {tier.name}</span>
                            </button>
                        </div>
                        {errors.tier_id && (
                            <p role="alert" className="max-w-xs text-right text-sm text-red-700">
                                {errors.tier_id}
                            </p>
                        )}
                    </>
                )}
            </Form>
        );
    };

    return (
        <AppLayout>
            <h1 className="text-3xl font-semibold tracking-tight">Change tier</h1>
            <p className="max-w-xl text-zinc-600">
                Your membership of{' '}
                <Link href={`/writers/${writer.slug}`} className="underline underline-offset-4 hover:text-zinc-900">
                    {writer.pen_name}
                </Link>
                . A higher tier is yours at once, and a new paid month starts today. A lower tier starts on {monthEnd}:
                until then you keep the tier you paid for, and nothing is paid back.
            </p>
            <ul className="divide-y divide-zinc-200 rounded-lg border border-zinc-200 bg-white">
                {tiers.map((tier) => (
                    <li key={tier.id} className="flex items-center justify-between gap-4 px-4 py-3">
                        <div className="flex min-w-0 flex-col">
                            <span className="font-medium">{tier.name}</span>
                            {tier.price !== null && tier.standing !== 'current' && (
                                <span className="text-sm text-zinc-600">
                                    {formatMoney(tier.price, tier.currency)} per month
                                    {tier.points > 0 && `, with ${formatPoints(tier.points)} for chapter goals`}
                                </span>
                            )}
                            {tier.description && (
                                <span className="text-sm whitespace-pre-line text-zinc-600">{tier.description}</span>
                            )}
                        </div>
                        <div className="shrink-0">{choice(tier)}</div>
                    </li>
                ))}
            </ul>
            {tiers.length < 2 && <p className="text-zinc-600">{writer.pen_name} has no other tier to change to.</p>}
            <p>
                <Link
                    href="/support"
                    className="text-sm text-zinc-600 underline underline-offset-4 hover:text-zinc-900"
                >
                    Back to your support
                </Link>
            </p>
        </AppLayout>
    );
}
