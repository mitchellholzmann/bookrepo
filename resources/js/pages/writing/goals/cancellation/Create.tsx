import { Form, Link } from '@inertiajs/react';

import AppLayout from '../../../../layouts/AppLayout';
import { formatMoney } from '../../../../lib/money';
import { formatPoints } from '../../../../lib/points';

interface Props {
    story: { id: number; title: string };
    goal: {
        id: number;
        title: string;
        currency: string;
        /** Readers brought the whole amount together. */
        reached: boolean;
    };
    /** How many contributions with money count for the goal, and what they add up to in cents. */
    contributions: number;
    amount: number;
    /** How many points members put into the goal. */
    points: number;
}

export default function Create({ story, goal, contributions, amount, points }: Props) {
    const goals = `/writing/stories/${story.id}/goals`;
    const total = formatMoney(amount, goal.currency);
    const back = [contributions > 0 && total, points > 0 && formatPoints(points)].filter(Boolean).join(' and ');

    return (
        <AppLayout>
            <p className="text-sm">
                <Link href={goals} className="text-zinc-600 underline underline-offset-4 hover:text-zinc-900">
                    Chapter goals of {story.title}
                </Link>
            </p>
            <h1 className="text-3xl font-semibold tracking-tight">Cancel {goal.title}</h1>
            <div className="flex max-w-xl flex-col gap-4">
                <ul className="flex list-disc flex-col gap-2 pl-5 text-zinc-700">
                    {contributions > 0 && (
                        <li>
                            {contributions === 1
                                ? `One contribution with money counts for this goal. Its ${total} goes back to the reader who gave it, the same way it was paid.`
                                : `${contributions} contributions with money count for this goal. Their ${total} goes back to the readers who gave it, the same way it was paid.`}
                        </li>
                    )}
                    {points > 0 && (
                        <li>
                            {points === 1
                                ? 'One point of a member is in this goal. It goes back to that member, who can use it for three more months.'
                                : `${points} points of members are in this goal. They go back to those members, who can use them for three more months.`}
                        </li>
                    )}
                    <li>What a reader gave above this goal, for the goals after it, stays with those goals.</li>
                    <li>Every one of these readers gets an email that says why it comes back.</li>
                    {contributions > 0 && (
                        <li>Stripe keeps the fee it charged for each payment, so those costs stay with you.</li>
                    )}
                    <li>
                        {goal.reached
                            ? 'Readers no longer see this goal as in progress.'
                            : 'The next goal in the queue starts to collect.'}
                    </li>
                </ul>
                <p className="font-medium">A cancelled goal cannot be opened again.</p>
                <Form action={`${goals}/${goal.id}/cancellation`} method="post" className="flex flex-col gap-3">
                    {({ processing, errors }) => (
                        <>
                            {errors.goal && (
                                <p role="alert" className="text-sm text-red-700">
                                    {errors.goal}
                                </p>
                            )}
                            <div className="flex items-center gap-4">
                                <button
                                    type="submit"
                                    disabled={processing}
                                    className="cursor-pointer rounded-md bg-red-700 px-4 py-2 text-sm font-medium text-white outline-offset-2 hover:bg-red-800 focus-visible:outline-2 focus-visible:outline-red-700 disabled:opacity-60"
                                >
                                    Cancel the goal and give back {back}
                                </button>
                                <Link
                                    href={`${goals}/${goal.id}/edit`}
                                    className="text-sm text-zinc-600 underline underline-offset-4 hover:text-zinc-900"
                                >
                                    Keep the goal
                                </Link>
                            </div>
                        </>
                    )}
                </Form>
            </div>
        </AppLayout>
    );
}
