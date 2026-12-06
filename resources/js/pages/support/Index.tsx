import { Form, Link } from '@inertiajs/react';

import AppLayout from '../../layouts/AppLayout';
import { formatDate } from '../../lib/dates';
import { formatMoney } from '../../lib/money';

interface Membership {
    id: number;
    tier: string;
    writer: { pen_name: string; slug: string };
    price: number;
    currency: string;
    state: 'running' | 'stopping' | 'payment_failed' | 'ended';
    /** When the paid month ends. The next payment is due then, unless the reader stopped. */
    renews_at: string | null;
    ended_at: string | null;
}

function standing(membership: Membership) {
    switch (membership.state) {
        case 'running':
            return membership.renews_at ? `Next payment on ${formatDate(membership.renews_at)}` : 'Running';
        case 'stopping':
            return membership.renews_at
                ? `Stopped. You keep the tier until ${formatDate(membership.renews_at)}.`
                : 'Stopped. You keep the tier until the time you paid for is over.';
        case 'payment_failed':
            return 'The last payment did not come through. It is tried again in the coming days.';
        case 'ended':
            return membership.ended_at ? `Ended on ${formatDate(membership.ended_at)}` : 'Ended';
    }
}

const quietButton =
    'cursor-pointer text-sm text-zinc-600 underline underline-offset-4 hover:text-zinc-900 disabled:opacity-60';

export default function Index({ memberships }: { memberships: Membership[] }) {
    return (
        <AppLayout>
            <h1 className="text-3xl font-semibold tracking-tight">Your support</h1>
            <p className="max-w-xl text-zinc-600">
                The memberships you pay for every month. When you stop one, you keep its tier until the time you paid
                for is over.
            </p>
            {memberships.length === 0 ? (
                <p className="text-zinc-600">
                    You are not a member yet. The page of a writer shows the tiers you can choose from.
                </p>
            ) : (
                <ul className="divide-y divide-zinc-200 rounded-lg border border-zinc-200 bg-white">
                    {memberships.map((membership) => (
                        <li key={membership.id} className="flex items-center justify-between gap-4 px-4 py-3">
                            <div className="flex min-w-0 flex-col">
                                <span className="font-medium">
                                    <Link
                                        href={`/writers/${membership.writer.slug}`}
                                        className="underline-offset-4 hover:underline"
                                    >
                                        {membership.writer.pen_name}
                                    </Link>
                                </span>
                                <span className="text-sm text-zinc-600">
                                    {membership.tier}, {formatMoney(membership.price, membership.currency)} per month
                                </span>
                                <span
                                    className={
                                        membership.state === 'payment_failed'
                                            ? 'text-sm text-red-700'
                                            : 'text-sm text-zinc-600'
                                    }
                                >
                                    {standing(membership)}
                                </span>
                            </div>
                            {membership.state !== 'ended' && (
                                <Form
                                    action={`/memberships/${membership.id}/cancellation`}
                                    method={membership.state === 'stopping' ? 'delete' : 'post'}
                                    options={{ preserveScroll: true }}
                                    className="shrink-0"
                                >
                                    {({ processing }) => (
                                        <button type="submit" disabled={processing} className={quietButton}>
                                            {membership.state === 'stopping' ? 'Keep membership' : 'Stop membership'}
                                            <span className="sr-only">
                                                : the tier {membership.tier} of {membership.writer.pen_name}
                                            </span>
                                        </button>
                                    )}
                                </Form>
                            )}
                        </li>
                    ))}
                </ul>
            )}
        </AppLayout>
    );
}
