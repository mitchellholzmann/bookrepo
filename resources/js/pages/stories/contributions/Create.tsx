import { Form, Link } from '@inertiajs/react';
import { useState } from 'react';

import Field from '../../../components/Field';
import GoalProgress from '../../../components/GoalProgress';
import SubmitButton from '../../../components/SubmitButton';
import AppLayout from '../../../layouts/AppLayout';
import { formatMoney, toAmountInput } from '../../../lib/money';

interface Props {
    story: { title: string; slug: string };
    /** The goal that collects now. */
    goal: {
        title: string;
        description: string | null;
        target: number;
        collected: number;
        /** The least someone can give at once, in cents. */
        minimum: number;
        currency: string;
    };
    /** Amounts in cents that can be picked with one click. */
    suggestions: number[];
    /** The name on the account of the reader. Empty when nobody is logged in. */
    name: string | null;
}

export default function Create({ story, goal, suggestions, name }: Props) {
    const [amount, setAmount] = useState(toAmountInput(suggestions[0] ?? goal.minimum));
    const guest = name === null;

    return (
        <AppLayout>
            <p className="text-sm">
                <Link
                    href={`/stories/${story.slug}`}
                    className="text-zinc-600 underline underline-offset-4 hover:text-zinc-900"
                >
                    {story.title}
                </Link>
            </p>
            <header className="flex flex-col gap-2">
                <h1 className="text-3xl font-semibold tracking-tight">Contribute to {goal.title}</h1>
                {goal.description && (
                    <p className="max-w-xl break-words whitespace-pre-line text-zinc-700">{goal.description}</p>
                )}
            </header>
            <div className="max-w-md">
                <GoalProgress
                    label={`Progress of ${goal.title}`}
                    collected={goal.collected}
                    target={goal.target}
                    currency={goal.currency}
                />
            </div>
            <p className="max-w-xl text-zinc-700">
                You pay once, right away. When your contribution brings in more than this goal still needs, the rest
                counts for the next goal of {story.title}.{' '}
                {guest
                    ? 'You do not need an account. On the next page you are asked for your email address, and the receipt goes there.'
                    : 'The receipt goes to the email address of your account.'}
            </p>
            <Form
                action={`/stories/${story.slug}/contributions`}
                method="post"
                className="flex max-w-md flex-col gap-4"
            >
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
                                        {formatMoney(cents, goal.currency)}
                                    </button>
                                );
                            })}
                        </div>
                        <Field
                            label={`Amount in ${goal.currency.toUpperCase()}`}
                            name="amount"
                            inputMode="decimal"
                            autoComplete="off"
                            required
                            value={amount}
                            onChange={(event) => setAmount(event.target.value)}
                            hint={`Pick an amount above or type your own, from ${toAmountInput(goal.minimum)}.`}
                            error={errors.amount}
                        />
                        {guest ? (
                            <Field
                                label="Your name"
                                name="name"
                                autoComplete="name"
                                maxLength={100}
                                hint="You can leave this empty. With a name you can be thanked when the goal is reached."
                                error={errors.name}
                            />
                        ) : (
                            <label className="flex items-center gap-2 text-sm">
                                <input
                                    type="checkbox"
                                    name="anonymous"
                                    value="true"
                                    className="size-4 accent-zinc-900"
                                />
                                Leave my name, {name}, out of it
                            </label>
                        )}
                        <SubmitButton processing={processing}>Go on to pay</SubmitButton>
                    </>
                )}
            </Form>
        </AppLayout>
    );
}
