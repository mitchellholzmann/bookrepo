import ReceivedPayments, { type ReceivedPaymentsPage } from '../../../components/ReceivedPayments';
import AppLayout from '../../../layouts/AppLayout';

export default function Index({ payments }: { payments: ReceivedPaymentsPage }) {
    return (
        <AppLayout>
            <h1 className="text-3xl font-semibold tracking-tight">Payments</h1>
            <p className="max-w-xl text-zinc-600">
                Everything readers paid you: the months of their memberships, donations, the chapters, stories and books
                they bought, and what they gave for your chapter goals.
            </p>
            <ReceivedPayments payments={payments} empty="Nobody has paid you yet." />
        </AppLayout>
    );
}
