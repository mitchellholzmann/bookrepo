import { Link } from '@inertiajs/react';

import AppLayout from '../../../layouts/AppLayout';
import { formatDate } from '../../../lib/dates';
import { formatMoney } from '../../../lib/money';

interface Donation {
    id: number;
    /** Empty when the giver left no name. */
    name: string | null;
    message: string | null;
    amount: number;
    currency: string;
    paid_at: string;
    /** How much of the donation went back, when any of it did, and when the last of that went back. */
    refunded: number | null;
    refunded_at: string | null;
}

function refund(donation: Donation) {
    if (donation.refunded === null || donation.refunded_at === null) {
        return null;
    }

    return donation.refunded >= donation.amount
        ? `Refunded on ${formatDate(donation.refunded_at)}`
        : `${formatMoney(donation.refunded, donation.currency)} refunded on ${formatDate(donation.refunded_at)}`;
}

interface Props {
    donations: {
        data: Donation[];
        current_page: number;
        prev_page_url: string | null;
        next_page_url: string | null;
    };
}

const pageLink = 'font-medium underline underline-offset-4';

export default function Index({ donations }: Props) {
    return (
        <AppLayout>
            <h1 className="text-3xl font-semibold tracking-tight">Donations</h1>
            <p className="max-w-xl text-zinc-600">
                What readers gave you once, with the message they left. Only you can read the messages.
            </p>
            {donations.data.length > 0 ? (
                <ul className="divide-y divide-zinc-200 rounded-lg border border-zinc-200 bg-white">
                    {donations.data.map((donation) => (
                        <li key={donation.id} className="flex flex-col gap-1 px-4 py-3">
                            <span className="font-medium">
                                {formatMoney(donation.amount, donation.currency)} from{' '}
                                {donation.name ?? 'someone who left no name'}
                            </span>
                            <span className="text-sm text-zinc-600">{formatDate(donation.paid_at)}</span>
                            {refund(donation) && <span className="text-sm text-zinc-600">{refund(donation)}</span>}
                            {donation.message && (
                                <p className="max-w-xl break-words whitespace-pre-line">{donation.message}</p>
                            )}
                        </li>
                    ))}
                </ul>
            ) : (
                <p className="text-zinc-600">
                    {donations.current_page > 1 ? 'There are no more donations.' : 'Nobody has given a donation yet.'}
                </p>
            )}
            {(donations.prev_page_url || donations.next_page_url) && (
                <nav aria-label="Pages of your donations" className="flex justify-between gap-6 text-sm">
                    {donations.prev_page_url ? (
                        <Link href={donations.prev_page_url} className={pageLink}>
                            Newer donations
                        </Link>
                    ) : (
                        <span />
                    )}
                    {donations.next_page_url && (
                        <Link href={donations.next_page_url} className={pageLink}>
                            Older donations
                        </Link>
                    )}
                </nav>
            )}
        </AppLayout>
    );
}
