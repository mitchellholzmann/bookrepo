import { Form, Link } from '@inertiajs/react';

import Field from '../../components/Field';
import SubmitButton from '../../components/SubmitButton';
import AppLayout from '../../layouts/AppLayout';

export default function Login() {
    return (
        <AppLayout>
            <h1 className="text-3xl font-semibold tracking-tight">Log in</h1>
            <Form action="/login" method="post" resetOnError={['password']} className="flex max-w-sm flex-col gap-4">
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
                        <Field
                            label="Password"
                            name="password"
                            type="password"
                            autoComplete="current-password"
                            required
                            error={errors.password}
                        />
                        <label className="flex items-center gap-2 text-sm">
                            <input type="checkbox" name="remember" value="true" className="size-4 accent-zinc-900" />
                            Keep me logged in
                        </label>
                        <div className="flex items-center gap-4">
                            <SubmitButton processing={processing}>Log in</SubmitButton>
                            <Link
                                href="/forgot-password"
                                className="text-sm text-zinc-600 underline underline-offset-4"
                            >
                                Forgot your password?
                            </Link>
                        </div>
                    </>
                )}
            </Form>
            <p className="text-sm text-zinc-600">
                New here?{' '}
                <Link href="/sign-up" className="font-medium text-zinc-900 underline underline-offset-4">
                    Sign up
                </Link>
            </p>
        </AppLayout>
    );
}
