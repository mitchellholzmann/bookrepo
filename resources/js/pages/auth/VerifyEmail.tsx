import { Form } from '@inertiajs/react';

import SubmitButton from '../../components/SubmitButton';
import AppLayout from '../../layouts/AppLayout';

export default function VerifyEmail({ email }: { email: string }) {
    return (
        <AppLayout>
            <h1 className="text-3xl font-semibold tracking-tight">Verify your email address</h1>
            <p className="text-zinc-600">
                We sent a link to <span className="font-medium text-zinc-900">{email}</span>. Open it to confirm that
                the address is yours. The link works for 60 minutes.
            </p>
            <Form action="/verify-email" method="post" className="flex flex-col gap-4">
                {({ processing }) => <SubmitButton processing={processing}>Send a new link</SubmitButton>}
            </Form>
        </AppLayout>
    );
}
