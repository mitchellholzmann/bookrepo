import { Form, Link } from '@inertiajs/react';

import { paidFor, payer, type ReceivedPayment } from '../../../components/ReceivedPayments';
import AppLayout from '../../../layouts/AppLayout';
import { formatDate } from '../../../lib/dates';
import { formatMoney } from '../../../lib/money';

interface Props {
    payment: ReceivedPayment;
    /** Whether the payment is for the month a membership is in, so that the membership ends with it. */
    ends_membership: boolean;
    /** Whether the payment was for the writer who is looking. An admin can refund for another writer. */
    yours: boolean;
}

/** What else changes when the money goes back. */
function consequence(payment: ReceivedPayment, endsMembership: boolean) {
    if (payment.donation_id !== null) {
        return null;
    }

    if (payment.book !== null) {
        return 'The book that was bought with it is no longer theirs to download, and its chapters are no longer theirs to read.';
    }

    if (payment.purchase_id !== null) {
        return payment.chapter === null
            ? 'The story that was bought with it is no longer theirs to read.'
            : 'The chapter that was bought with it is no longer theirs to read.';
    }

    if (payment.contribution_id !== null) {
        return 'It no longer counts for the chapter goals of the story. A goal that was reached with it stays reached.';
    }

    return endsMembership
        ? 'This payment is for the month the membership is in now, so the membership ends at once.'
        : 'The membership stays as it is, because this payment is not for the month it is in now.';
}

export default function Create({ payment, ends_membership, yours }: Props) {
    const left = payment.amount - (payment.refunded ?? 0);
    const list = yours ? '/writing/payments' : '/admin/payments';
    const also = consequence(payment, ends_membership);

    return (
        <AppLayout>
            <h1 className="text-3xl font-semibold tracking-tight">Refund a payment</h1>
            <div className="flex max-w-xl flex-col gap-4">
                <p>
                    <span className="font-medium">
                        {formatMoney(payment.amount, payment.currency)} from {payer(payment)}
                    </span>
                    <span className="block text-sm text-zinc-600">
                        {paidFor(payment)}
                        {!yours && ` for ${payment.writer}`}, paid on {formatDate(payment.paid_at)}
                    </span>
                </p>
                <ul className="flex list-disc flex-col gap-2 pl-5 text-zinc-700">
                    {left < payment.amount ? (
                        <li>
                            {formatMoney(payment.amount - left, payment.currency)} of this payment went back before. The
                            other {formatMoney(left, payment.currency)} goes back now, the same way it was paid.
                        </li>
                    ) : (
                        <li>The whole amount goes back, the same way it was paid.</li>
                    )}
                    <li>It can take 5 to 10 business days before the money shows up.</li>
                    {also && <li>{also}</li>}
                    <li>Whoever paid gets an email that says the money is on its way.</li>
                    <li>Stripe usually keeps the fee it charged for the payment.</li>
                </ul>
                <p className="font-medium">A refund cannot be undone.</p>
                <Form action={`/payments/${payment.id}/refund`} method="post" className="flex flex-col gap-3">
                    {({ processing, errors }) => (
                        <>
                            {errors.payment && (
                                <p role="alert" className="text-sm text-red-700">
                                    {errors.payment}
                                </p>
                            )}
                            <div className="flex items-center gap-4">
                                <button
                                    type="submit"
                                    disabled={processing}
                                    className="cursor-pointer rounded-md bg-red-700 px-4 py-2 text-sm font-medium text-white outline-offset-2 hover:bg-red-800 focus-visible:outline-2 focus-visible:outline-red-700 disabled:opacity-60"
                                >
                                    Refund {formatMoney(left, payment.currency)}
                                </button>
                                <Link
                                    href={list}
                                    className="text-sm text-zinc-600 underline underline-offset-4 hover:text-zinc-900"
                                >
                                    Do not refund
                                </Link>
                            </div>
                        </>
                    )}
                </Form>
            </div>
        </AppLayout>
    );
}
