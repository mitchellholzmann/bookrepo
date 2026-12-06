import { Form, Link } from '@inertiajs/react';
import { useState } from 'react';

import Field from '../../../components/Field';
import SelectField from '../../../components/SelectField';
import SubmitButton from '../../../components/SubmitButton';
import AppLayout from '../../../layouts/AppLayout';
import { fromLocalInput, toLocalInput } from '../../../lib/dates';

interface Props {
    tiers: { id: number; name: string }[];
}

export default function Create({ tiers }: Props) {
    const [lastDay, setLastDay] = useState('');

    return (
        <AppLayout>
            <p className="text-sm">
                <Link
                    href="/writing/supporters"
                    className="text-zinc-600 underline underline-offset-4 hover:text-zinc-900"
                >
                    All supporters
                </Link>
            </p>
            <h1 className="text-3xl font-semibold tracking-tight">Give a tier</h1>
            {tiers.length === 0 ? (
                <p className="text-zinc-600">
                    You have no tiers to give yet.{' '}
                    <Link href="/writing/tiers/create" className="text-zinc-900 underline underline-offset-4">
                        Add a tier
                    </Link>{' '}
                    first.
                </p>
            ) : (
                <>
                    <p className="max-w-xl text-zinc-600">
                        Give a reader a tier without payment, as a gift or to let them read along before the rest. The
                        reader needs an account on this site.
                    </p>
                    <Form action="/writing/supporters" method="post" className="flex max-w-xl flex-col gap-4">
                        {({ errors, processing }) => (
                            <>
                                <Field
                                    label="Email address of the reader"
                                    name="email"
                                    type="email"
                                    required
                                    error={errors.email}
                                />
                                <SelectField
                                    label="Tier"
                                    name="tier_id"
                                    options={tiers.map((tier): [string, string] => [String(tier.id), tier.name])}
                                    error={errors.tier_id}
                                />
                                <div className="flex flex-col gap-1.5">
                                    <label htmlFor="last_day" className="text-sm font-medium">
                                        Last day
                                    </label>
                                    <input
                                        id="last_day"
                                        type="date"
                                        value={lastDay}
                                        min={toLocalInput(new Date()).slice(0, 10)}
                                        onChange={(event) => setLastDay(event.target.value)}
                                        aria-invalid={errors.ends_at ? true : undefined}
                                        aria-describedby={
                                            errors.ends_at ? 'last_day-hint last_day-error' : 'last_day-hint'
                                        }
                                        className="self-start rounded-md border border-zinc-300 bg-white px-3 py-2 text-sm outline-offset-2 focus-visible:outline-2 focus-visible:outline-zinc-900 aria-invalid:border-red-600"
                                    />
                                    <p id="last_day-hint" className="text-sm text-zinc-600">
                                        Leave this empty to give the tier without an end date.
                                    </p>
                                    {errors.ends_at && (
                                        <p id="last_day-error" className="text-sm text-red-700">
                                            {errors.ends_at}
                                        </p>
                                    )}
                                </div>
                                <input
                                    type="hidden"
                                    name="ends_at"
                                    value={lastDay ? fromLocalInput(`${lastDay}T23:59:59`) : ''}
                                />
                                <SubmitButton processing={processing}>Give tier</SubmitButton>
                            </>
                        )}
                    </Form>
                </>
            )}
        </AppLayout>
    );
}
