import { Form, Link } from '@inertiajs/react';

import Field from '../../../components/Field';
import GoalProgress from '../../../components/GoalProgress';
import SubmitButton from '../../../components/SubmitButton';
import AppLayout from '../../../layouts/AppLayout';
import { formatPoints } from '../../../lib/points';

interface Props {
    story: { title: string; slug: string };
    /** The pen name of the writer of the story, who the points of the reader are with. */
    writer: string;
    /** The goal that collects now. */
    goal: {
        title: string;
        description: string | null;
        target: number;
        collected: number;
        currency: string;
    };
    /** How many points the reader has to use. */
    balance: number;
    /** How many of those fit in what is left of the goal. */
    most: number;
    /** The name on the account of the reader. */
    name: string;
}

export default function Create({ story, writer, goal, balance, most, name }: Props) {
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
                <h1 className="text-3xl font-semibold tracking-tight">Use your points for {goal.title}</h1>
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
            {balance === 0 ? (
                <p className="max-w-xl text-zinc-700">
                    You have no points to use with {writer}. Points come with some of the tiers of {writer}, with every
                    month you pay for.
                </p>
            ) : most === 0 ? (
                <p className="max-w-xl text-zinc-700">
                    You have {formatPoints(balance)} with {writer}, but less than 1.00 is left to fill in this goal, so
                    no point fits in it. The next goal can take them.
                </p>
            ) : (
                <>
                    <p className="max-w-xl text-zinc-700">
                        You have {formatPoints(balance)} with {writer}. Every point you put in fills 1.00 of this goal
                        and costs you nothing. Points that are in a goal stay there, unless {writer} cancels the goal.
                        {most < balance && ` What is left of this goal takes ${formatPoints(most)}.`}
                    </p>
                    <Form
                        action={`/stories/${story.slug}/points`}
                        method="post"
                        className="flex max-w-md flex-col gap-4"
                    >
                        {({ errors, processing }) => (
                            <>
                                <Field
                                    label="Points to put in"
                                    name="points"
                                    type="number"
                                    min={1}
                                    max={most}
                                    defaultValue={most}
                                    required
                                    error={errors.points}
                                />
                                <label className="flex items-center gap-2 text-sm">
                                    <input
                                        type="checkbox"
                                        name="anonymous"
                                        value="true"
                                        className="size-4 accent-zinc-900"
                                    />
                                    Leave my name, {name}, out of it
                                </label>
                                <SubmitButton processing={processing}>Put in points</SubmitButton>
                            </>
                        )}
                    </Form>
                </>
            )}
            <p className="text-sm">
                <Link href="/points" className="text-zinc-600 underline underline-offset-4 hover:text-zinc-900">
                    Your points
                </Link>
            </p>
        </AppLayout>
    );
}
