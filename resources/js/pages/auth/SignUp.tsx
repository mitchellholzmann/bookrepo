import { Form, Link } from '@inertiajs/react';

import Field from '../../components/Field';
import SubmitButton from '../../components/SubmitButton';
import AppLayout from '../../layouts/AppLayout';

export default function SignUp() {
    return (
        <AppLayout>
            <h1 className="text-3xl font-semibold tracking-tight">Sign up</h1>
            <Form
                action="/sign-up"
                method="post"
                resetOnError={['password', 'password_confirmation']}
                className="flex max-w-sm flex-col gap-4"
            >
                {({ errors, processing }) => (
                    <>
                        <Field label="Name" name="name" autoComplete="name" required error={errors.name} />
                        <Field
                            label="Email address"
                            name="email"
                            type="email"
                            autoComplete="email"
                            required
                            error={errors.email}
                        />
                        <Field
                            label="Password"
                            name="password"
                            type="password"
                            autoComplete="new-password"
                            required
                            error={errors.password}
                        />
                        <Field
                            label="Confirm password"
                            name="password_confirmation"
                            type="password"
                            autoComplete="new-password"
                            required
                        />
                        <SubmitButton processing={processing}>Sign up</SubmitButton>
                    </>
                )}
            </Form>
            <p className="text-sm text-zinc-600">
                Already have an account?{' '}
                <Link href="/login" className="font-medium text-zinc-900 underline underline-offset-4">
                    Log in
                </Link>
            </p>
        </AppLayout>
    );
}
