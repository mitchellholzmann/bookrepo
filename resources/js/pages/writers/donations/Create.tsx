import { Form, Link } from '@inertiajs/react';
import { useState } from 'react';

import Field from '../../../components/Field';
import SubmitButton from '../../../components/SubmitButton';
import TextAreaField from '../../../components/TextAreaField';
import AppLayout from '../../../layouts/AppLayout';
import { formatMoney, toAmountInput } from '../../../lib/money';

interface Props {
    writer: { pen_name: string; slug: string };
    currency: string;
    /** Amounts in cents that can be picked with one click. */
    suggestions: number[];
    /** Nobody is logged in. */
    guest: boolean;
}

export default function Create({ writer, currency, suggestions, guest }: Props) {
    const [amount, setAmount] = useState(toAmountInput(suggestions[0] ?? null));

    return (
        <AppLayout>
            <p className="text-sm">
                <Link
                    href={`/writers/${writer.slug}`}
                    className="text-zinc-600 underline underline-offset-4 hover:text-zinc-900"
                >
                    {writer.pen_name}
                </Link>
            </p>
            <header className="flex flex-col gap-2">
                <h1 className="text-3xl font-semibold tracking-tight">Donate to {writer.pen_name}</h1>
                <p className="max-w-xl text-zinc-700">
                    You give once and nothing is charged again.{' '}
                    {guest
                        ? 'You do not need an account. On the next page you are asked for your email address, and the receipt goes there.'
                        : 'The receipt goes to the email address of your account.'}
                </p>
            </header>
            <Form action={`/writers/${writer.slug}/donations`} method="post" className="flex max-w-md flex-col gap-4">
                {({ errors, processing }) => (
                    <>
                        <div role="group" aria-label="Amounts to pick from" className="flex flex-wrap gap-2">
                            {suggestions.map((cents) => {
                                const picked = amount === toAmountInput(cents);

                                return (
                                    <button
                                        key={cents}
                                        type="button"
                                        aria-pressed={picked}
                                        onClick={() => setAmount(toAmountInput(cents))}
                                        className={
                                            picked
                                                ? 'rounded-md border border-zinc-900 bg-zinc-900 px-4 py-2 text-sm font-medium text-white outline-offset-2 focus-visible:outline-2 focus-visible:outline-zinc-900'
                                                : 'rounded-md border border-zinc-300 bg-white px-4 py-2 text-sm font-medium outline-offset-2 hover:border-zinc-900 focus-visible:outline-2 focus-visible:outline-zinc-900'
                                        }
                                    >
                                        {formatMoney(cents, currency)}
                                    </button>
                                );
                            })}
                        </div>
                        <Field
                            label={`Amount in ${currency.toUpperCase()}`}
                            name="amount"
                            inputMode="decimal"
                            autoComplete="off"
                            required
                            value={amount}
                            onChange={(event) => setAmount(event.target.value)}
                            hint="Pick an amount above or type your own, from 1.00."
                            error={errors.amount}
                        />
                        {guest && (
                            <Field
                                label="Your name"
                                name="name"
                                autoComplete="name"
                                maxLength={100}
                                hint={`You can leave this empty. ${writer.pen_name} sees it with your donation.`}
                                error={errors.name}
                            />
                        )}
                        <TextAreaField
                            label={`A message for ${writer.pen_name}`}
                            name="message"
                            rows={4}
                            maxLength={500}
                            hint={`You can leave this empty. Only ${writer.pen_name} reads it.`}
                            error={errors.message}
                        />
                        <SubmitButton processing={processing}>Go on to pay</SubmitButton>
                    </>
                )}
            </Form>
        </AppLayout>
    );
}
