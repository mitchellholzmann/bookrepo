import ReceivedPayments, { type ReceivedPaymentsPage } from '../../../components/ReceivedPayments';
import AppLayout from '../../../layouts/AppLayout';

export default function Index({ payments }: { payments: ReceivedPaymentsPage }) {
    return (
        <AppLayout>
            <h1 className="text-3xl font-semibold tracking-tight">All payments</h1>
            <p className="max-w-xl text-zinc-600">
                Every payment that came in on this site, for whichever writer it was, with what went back of it.
            </p>
            <ReceivedPayments payments={payments} withWriter empty="Nobody has paid anything yet." />
        </AppLayout>
    );
}
