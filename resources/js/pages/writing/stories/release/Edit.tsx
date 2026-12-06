import { Form, Link } from '@inertiajs/react';
import { type ReactNode, useState } from 'react';

import Field from '../../../../components/Field';
import SubmitButton from '../../../../components/SubmitButton';
import AppLayout from '../../../../layouts/AppLayout';

type Mode = 'open' | 'by_days' | 'by_chapters';

interface Props {
    story: {
        id: number;
        title: string;
        mode: Mode;
        public_wait: number;
    };
    tiers: {
        id: number;
        name: string;
        wait: number;
    }[];
}

const units: Record<Exclude<Mode, 'open'>, { legend: string; hint: string }> = {
    by_days: {
        legend: 'Days to wait',
        hint: 'The number of days after a chapter comes out before these readers can open it. With 0 they read it at once.',
    },
    by_chapters: {
        legend: 'Chapters to stay behind',
        hint: 'The number of newest chapters these readers cannot open yet. With 0 they read every chapter that is out.',
    },
};

export default function Edit({ story, tiers }: Props) {
    const [mode, setMode] = useState(story.mode);

    return (
        <AppLayout>
            <p className="text-sm">
                <Link
                    href={`/writing/stories/${story.id}`}
                    className="text-zinc-600 underline underline-offset-4 hover:text-zinc-900"
                >
                    Back to the story
                </Link>
            </p>
            <h1 className="text-3xl font-semibold tracking-tight">Early access</h1>
            <p className="max-w-xl text-zinc-600">
                Decide when the chapters of {story.title} open to readers, and how much sooner readers with a tier get
                them.
            </p>
            <Form action={`/writing/stories/${story.id}/release`} method="put" className="flex max-w-xl flex-col gap-6">
                {({ errors, processing }) => (
                    <>
                        <fieldset className="flex flex-col gap-3">
                            <legend className="mb-3 text-sm font-medium">How chapters open</legend>
                            <Choice value="open" chosen={mode} onChoose={setMode} label="Open">
                                Everyone can read a chapter as soon as it is out.
                            </Choice>
                            <Choice value="by_days" chosen={mode} onChoose={setMode} label="After some days">
                                A chapter opens a number of days after it came out.
                            </Choice>
                            <Choice
                                value="by_chapters"
                                chosen={mode}
                                onChoose={setMode}
                                label="Behind by some chapters"
                            >
                                The newest chapters stay closed. Each new chapter opens the oldest closed one.
                            </Choice>
                            {errors.mode && <p className="text-sm text-red-700">{errors.mode}</p>}
                        </fieldset>
                        {mode !== 'open' && (
                            <fieldset className="flex flex-col gap-4">
                                <legend className="mb-1 text-sm font-medium">{units[mode].legend}</legend>
                                <p className="text-sm text-zinc-600">
                                    {units[mode].hint} A tier cannot wait longer than a lower tier.
                                </p>
                                <Field
                                    label="Readers without a tier"
                                    name="public_wait"
                                    type="number"
                                    min={0}
                                    max={3650}
                                    defaultValue={story.public_wait}
                                    required
                                    error={errors.public_wait}
                                />
                                {tiers.map((tier, index) => (
                                    <div key={tier.id}>
                                        <input type="hidden" name={`tiers[${index}][id]`} value={tier.id} />
                                        <Field
                                            label={`Tier ${tier.name}`}
                                            name={`tiers[${index}][wait]`}
                                            type="number"
                                            min={0}
                                            max={3650}
                                            defaultValue={tier.wait}
                                            required
                                            error={errors[`tiers.${index}.wait`]}
                                        />
                                    </div>
                                ))}
                                {tiers.length === 0 && (
                                    <p className="text-sm text-zinc-600">
                                        You have no tiers yet, so every reader waits the same.{' '}
                                        <Link
                                            href="/writing/tiers/create"
                                            className="text-zinc-900 underline underline-offset-4"
                                        >
                                            Add a tier
                                        </Link>{' '}
                                        to let supporters read sooner.
                                    </p>
                                )}
                            </fieldset>
                        )}
                        <SubmitButton processing={processing}>Save</SubmitButton>
                    </>
                )}
            </Form>
        </AppLayout>
    );
}

interface ChoiceProps {
    value: Mode;
    chosen: Mode;
    onChoose: (mode: Mode) => void;
    label: string;
    children: ReactNode;
}

function Choice({ value, chosen, onChoose, label, children }: ChoiceProps) {
    return (
        <label className="flex items-start gap-3">
            <input
                type="radio"
                name="mode"
                value={value}
                checked={chosen === value}
                onChange={() => onChoose(value)}
                className="mt-1 size-4 accent-zinc-900"
            />
            <span className="flex flex-col">
                <span className="text-sm font-medium">{label}</span>
                <span className="text-sm text-zinc-600">{children}</span>
            </span>
        </label>
    );
}
