import { Form, Link } from '@inertiajs/react';

import Field from '../../components/Field';
import SubmitButton from '../../components/SubmitButton';
import AppLayout from '../../layouts/AppLayout';

export default function ForgotPassword() {
    return (
        <AppLayout>
            <h1 className="text-3xl font-semibold tracking-tight">Forgot your password?</h1>
            <p className="text-zinc-600">
                Enter the email address of your account and we will send you a link to choose a new password.
            </p>
            <Form action="/forgot-password" method="post" resetOnSuccess className="flex max-w-sm flex-col gap-4">
                {({ errors, processing }) => (
                    <>
                        <Field
                            label="Email address"
                            name="email"
                            type="email"
                            autoComplete="email"
                            required
                            error={errors.email}
                        />
                        <SubmitButton processing={processing}>Send the link</SubmitButton>
                    </>
                )}
            </Form>
            <p className="text-sm text-zinc-600">
                Remembered it?{' '}
                <Link href="/login" className="font-medium text-zinc-900 underline underline-offset-4">
                    Log in
                </Link>
            </p>
        </AppLayout>
    );
}
