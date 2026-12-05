import { Form, Link } from '@inertiajs/react';

import Field from '../../components/Field';
import SubmitButton from '../../components/SubmitButton';
import AppLayout from '../../layouts/AppLayout';

interface Props {
    honeypot: {
        enabled: boolean;
        name_field: string;
        timing_field: string;
        token: string;
    };
}

export default function SignUp({ honeypot }: Props) {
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
                        {honeypot.enabled && (
                            <div hidden aria-hidden="true">
                                <input
                                    type="text"
                                    name={honeypot.name_field}
                                    defaultValue=""
                                    autoComplete="off"
                                    tabIndex={-1}
                                />
                                <input type="hidden" name={honeypot.timing_field} value={honeypot.token} />
                            </div>
                        )}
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
