import { Link } from '@inertiajs/react';

import { formatDate } from '../lib/dates';
import { formatMoney } from '../lib/money';

export interface ReceivedPayment {
    id: number;
    amount: number;
    currency: string;
    paid_at: string;
    /** The pen name of the writer the money was for. */
    writer: string;
    /** The name of the reader who paid for a membership or bought something. */
    reader: string | null;
    /** Set when the payment is a donation. */
    donation_id: number | null;
    /** The name the giver of a donation left, when they left one. */
    giver: string | null;
    /** Set when the payment is for something that was bought. */
    purchase_id: number | null;
    /** Set when the payment is for the chapter goals of a story. A payment that is none of these is for a membership. */
    contribution_id: number | null;
    /** The name of whoever gave for the goals, unless they did not want to be named. */
    contributor: string | null;
    tier: string | null;
    story: string | null;
    chapter: string | null;
    /** The title of the book that was bought. */
    book: string | null;
    /** How much of the payment went back, when any of it did, and when the last of that went back. */
    refunded: number | null;
    refunded_at: string | null;
}

export interface ReceivedPaymentsPage {
    data: ReceivedPayment[];
    current_page: number;
    prev_page_url: string | null;
    next_page_url: string | null;
}

export function payer(payment: ReceivedPayment) {
    if (payment.donation_id !== null) {
        return payment.giver ?? 'someone who left no name';
    }

    if (payment.contribution_id !== null) {
        return payment.contributor ?? 'someone who left no name';
    }

    return payment.reader ?? 'a reader';
}

export function paidFor(payment: ReceivedPayment) {
    if (payment.donation_id !== null) {
        return 'Donation';
    }

    if (payment.book !== null) {
        return `${payment.book}, book`;
    }

    if (payment.purchase_id !== null) {
        return payment.chapter === null
            ? `${payment.story}, the whole story`
            : `${payment.story}, chapter ${payment.chapter}`;
    }

    if (payment.contribution_id !== null) {
        return `Chapter goals of ${payment.story}`;
    }

    return `Membership, tier ${payment.tier}`;
}

function refund(payment: ReceivedPayment) {
    if (payment.refunded === null || payment.refunded_at === null) {
        return null;
    }

    return payment.refunded >= payment.amount
        ? `Refunded on ${formatDate(payment.refunded_at)}`
        : `${formatMoney(payment.refunded, payment.currency)} refunded on ${formatDate(payment.refunded_at)}`;
}

const pageLink = 'font-medium underline underline-offset-4';

interface Props {
    payments: ReceivedPaymentsPage;
    /** Whether each line names the writer the money was for. */
    withWriter?: boolean;
    empty: string;
}

/** Payments that came in, newest first, for the writer they were for or for an admin. */
export default function ReceivedPayments({ payments, withWriter = false, empty }: Props) {
    return (
        <>
            {payments.data.length > 0 ? (
                <ul className="divide-y divide-zinc-200 rounded-lg border border-zinc-200 bg-white">
                    {payments.data.map((payment) => (
                        <li key={payment.id} className="flex items-start justify-between gap-4 px-4 py-3">
                            <div className="flex flex-col gap-1">
                                <span className="font-medium">
                                    {formatMoney(payment.amount, payment.currency)} from {payer(payment)}
                                </span>
                                <span className="text-sm text-zinc-600">
                                    {paidFor(payment)}
                                    {withWriter && ` for ${payment.writer}`}, paid on {formatDate(payment.paid_at)}
                                </span>
                                {refund(payment) && <span className="text-sm text-zinc-600">{refund(payment)}</span>}
                            </div>
                            {(payment.refunded ?? 0) < payment.amount && (
                                <Link
                                    href={`/payments/${payment.id}/refund/create`}
                                    className="shrink-0 text-sm text-zinc-600 underline underline-offset-4 hover:text-zinc-900"
                                >
                                    Refund
                                    <span className="sr-only">
                                        : {formatMoney(payment.amount, payment.currency)} from {payer(payment)}, paid on{' '}
                                        {formatDate(payment.paid_at)}
                                    </span>
                                </Link>
                            )}
                        </li>
                    ))}
                </ul>
            ) : (
                <p className="text-zinc-600">{payments.current_page > 1 ? 'There are no more payments.' : empty}</p>
            )}
            {(payments.prev_page_url || payments.next_page_url) && (
                <nav aria-label="Pages of payments" className="flex justify-between gap-6 text-sm">
                    {payments.prev_page_url ? (
                        <Link href={payments.prev_page_url} className={pageLink}>
                            Newer payments
                        </Link>
                    ) : (
                        <span />
                    )}
                    {payments.next_page_url && (
                        <Link href={payments.next_page_url} className={pageLink}>
                            Older payments
                        </Link>
                    )}
                </nav>
            )}
        </>
    );
}
