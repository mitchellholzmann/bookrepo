import { Link } from '@inertiajs/react';

import AppLayout from '../../layouts/AppLayout';
import { formatDate } from '../../lib/dates';
import { formatMoney } from '../../lib/money';

interface Payment {
    id: number;
    amount: number;
    currency: string;
    paid_at: string;
    /** Set when the payment is a donation. */
    donation_id: number | null;
    /** Set when the payment is for something that was bought. */
    purchase_id: number | null;
    /** Set when the payment is for the chapter goals of a story. A payment that is none of these is for a membership. */
    contribution_id: number | null;
    /** The pen name of the writer the money went to. */
    writer: string;
    /** The title of the story that was bought, that the bought chapter or book is from, or that has the goals. */
    story: string | null;
    /** The title of the chapter that was bought. */
    chapter: string | null;
    /** The title of the book that was bought. */
    book: string | null;
    /** How much of the payment went back, when any of it did, and when the last of that went back. */
    refunded: number | null;
    refunded_at: string | null;
}

/** What went back of a payment, for the line under it. */
function refund(payment: Payment) {
    if (payment.refunded === null || payment.refunded_at === null) {
        return null;
    }

    return payment.refunded >= payment.amount
        ? `Refunded on ${formatDate(payment.refunded_at)}`
        : `${formatMoney(payment.refunded, payment.currency)} refunded on ${formatDate(payment.refunded_at)}`;
}

/** What a payment was for, to follow the amount. */
function purpose(payment: Payment) {
    if (payment.donation_id !== null) {
        return `as a donation to ${payment.writer}`;
    }

    if (payment.book !== null) {
        return `for the book ${payment.book}`;
    }

    if (payment.purchase_id !== null) {
        return payment.chapter === null
            ? `for the story ${payment.story}`
            : `for the chapter ${payment.chapter} of ${payment.story}`;
    }

    if (payment.contribution_id !== null) {
        return `for the chapter goals of ${payment.story}`;
    }

    return `for your membership of ${payment.writer}`;
}

interface Props {
    payments: {
        data: Payment[];
        current_page: number;
        prev_page_url: string | null;
        next_page_url: string | null;
    };
}

const pageLink = 'font-medium underline underline-offset-4';

export default function Index({ payments }: Props) {
    return (
        <AppLayout>
            <p className="text-sm">
                <Link href="/support" className="text-zinc-600 underline underline-offset-4 hover:text-zinc-900">
                    Your support
                </Link>
            </p>
            <h1 className="text-3xl font-semibold tracking-tight">Your payments</h1>
            {payments.data.length > 0 ? (
                <>
                    <p className="max-w-xl text-zinc-600">
                        Every payment has a receipt. It opens on a page of Stripe, the company that handles the
                        payments, where you can download it.
                    </p>
                    <ul className="divide-y divide-zinc-200 rounded-lg border border-zinc-200 bg-white">
                        {payments.data.map((payment) => (
                            <li key={payment.id} className="flex items-center justify-between gap-4 px-4 py-3">
                                <div className="flex min-w-0 flex-col">
                                    <span className="font-medium">
                                        {formatMoney(payment.amount, payment.currency)} {purpose(payment)}
                                    </span>
                                    <span className="text-sm text-zinc-600">{formatDate(payment.paid_at)}</span>
                                    {refund(payment) && (
                                        <span className="text-sm text-zinc-600">{refund(payment)}</span>
                                    )}
                                </div>
                                {/* The receipt is on another site, so this is a plain link that leaves the page. */}
                                <a
                                    href={`/payments/${payment.id}/receipt`}
                                    className="shrink-0 text-sm text-zinc-600 underline underline-offset-4 hover:text-zinc-900"
                                >
                                    Receipt
                                    <span className="sr-only">
                                        {' '}
                                        of {formatDate(payment.paid_at)} for {payment.writer}
                                    </span>
                                </a>
                            </li>
                        ))}
                    </ul>
                </>
            ) : (
                <p className="text-zinc-600">
                    {payments.current_page > 1 ? 'There are no more payments.' : 'You have not paid for anything yet.'}
                </p>
            )}
            {(payments.prev_page_url || payments.next_page_url) && (
                <nav aria-label="Pages of your payments" className="flex justify-between gap-6 text-sm">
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
        </AppLayout>
    );
}
