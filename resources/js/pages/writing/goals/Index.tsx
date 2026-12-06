import { Link, router } from '@inertiajs/react';
import { useState } from 'react';

import AppLayout from '../../../layouts/AppLayout';
import { formatDate } from '../../../lib/dates';
import { formatMoney } from '../../../lib/money';
import type { PublishState } from '../../../lib/publishState';

interface Goal {
    id: number;
    title: string;
    description: string | null;
    target: number;
    minimum: number;
    currency: string;
    /** What readers brought together so far, in cents. */
    collected: number;
    /** The part of that which came as points, in cents. Points bring in no money. */
    in_points: number;
    /** Set when readers brought the whole amount together. */
    funded_at: string | null;
    /** Readers gave to this goal, so it keeps its place in the queue. */
    has_money: boolean;
    cancelled_at: string | null;
    /** How many contributions still count for the goal. For a cancelled goal they are on their way back. */
    to_give_back: number;
    /** The chapter that came from the goal, once the writer said which one it is. */
    chapter: { title: string; state: PublishState } | null;
}

interface Props {
    story: { id: number; title: string };
    goals: Goal[];
    /** What readers gave above the last goal, for each currency. It goes to the next goal. */
    waiting: { amount: number; currency: string }[];
}

/** Where a goal stands, to follow its amount. */
function standing(goal: Goal, collects: boolean) {
    if (goal.cancelled_at !== null) {
        const back =
            goal.to_give_back === 0
                ? 'What readers gave went back to them.'
                : goal.to_give_back === 1
                  ? 'One contribution is still on its way back.'
                  : `${goal.to_give_back} contributions are still on their way back.`;

        return `Cancelled on ${formatDate(goal.cancelled_at)}. ${back}`;
    }

    if (goal.funded_at !== null) {
        return `Reached on ${formatDate(goal.funded_at)}`;
    }

    if (!collects) {
        return 'Waits for the goals before it';
    }

    return `Collects now, ${formatMoney(goal.collected, goal.currency)} brought together`;
}

/** What readers see of a goal they brought together. */
function chapterNote(goal: Goal) {
    if (goal.chapter === null) {
        return 'No chapter yet. Readers see that you are working on it. Open the goal to say which chapter it is.';
    }

    if (goal.chapter.state !== 'published') {
        return `Its chapter is ${goal.chapter.title}, which is not out yet`;
    }

    return `Its chapter is ${goal.chapter.title}`;
}

const moveButton =
    'cursor-pointer rounded-md border border-zinc-300 px-2 py-1 text-sm outline-offset-2 hover:bg-zinc-100 focus-visible:outline-2 focus-visible:outline-zinc-900 disabled:cursor-default disabled:opacity-40 disabled:hover:bg-transparent';

export default function Index({ story, goals, waiting }: Props) {
    const [message, setMessage] = useState('');
    const [error, setError] = useState('');
    const base = `/writing/stories/${story.id}`;
    const collecting = goals.findIndex((goal) => goal.funded_at === null && goal.cancelled_at === null);

    /** Whether the goal at this place can swap with the one at the other place. */
    function canMove(index: number, to: number) {
        return to >= 0 && to < goals.length && !goals[index].has_money && !goals[to].has_money;
    }

    function move(index: number, to: number) {
        const next = [...goals];
        const [goal] = next.splice(index, 1);
        next.splice(to, 0, goal);

        setMessage('');
        setError('');

        router.put(
            `${base}/goal-order`,
            { goals: next.map((each) => each.id) },
            {
                preserveScroll: true,
                onSuccess: () => setMessage(`Saved. ${goal.title} is now goal ${to + 1} of ${next.length}.`),
                onError: (errors) => setError(errors.goals ?? 'The new order could not be saved.'),
            },
        );
    }

    return (
        <AppLayout>
            <p className="text-sm">
                <Link href={base} className="text-zinc-600 underline underline-offset-4 hover:text-zinc-900">
                    {story.title}
                </Link>
            </p>
            <div className="flex items-center justify-between gap-6">
                <h1 className="text-3xl font-semibold tracking-tight">Chapter goals</h1>
                <Link
                    href={`${base}/goals/create`}
                    className="rounded-md bg-zinc-900 px-4 py-2 text-sm font-medium text-white outline-offset-2 hover:bg-zinc-700 focus-visible:outline-2 focus-visible:outline-zinc-900"
                >
                    New goal
                </Link>
            </div>
            <p className="max-w-xl text-zinc-600">
                Readers bring the amount of a goal together for an extra chapter. The goals form a queue: the first one
                collects, and the next one starts when it is reached. A goal that readers gave to keeps its place and
                its amount. Members can also fill a goal with the points of their tier, and that part brings in no
                money.
            </p>
            {goals.length === 0 ? (
                <p className="text-zinc-600">This story has no goals yet.</p>
            ) : (
                <ol className="divide-y divide-zinc-200 rounded-lg border border-zinc-200 bg-white">
                    {goals.map((goal, index) => (
                        <li key={goal.id} className="flex items-start justify-between gap-4 px-4 py-3">
                            <div className="flex flex-col gap-1">
                                <Link
                                    href={`${base}/goals/${goal.id}/edit`}
                                    className="font-medium underline underline-offset-4"
                                >
                                    {goal.title}
                                </Link>
                                <span className="text-sm text-zinc-600">
                                    {formatMoney(goal.target, goal.currency)}, from{' '}
                                    {formatMoney(goal.minimum, goal.currency)} at a time
                                </span>
                                <span className="text-sm text-zinc-600">{standing(goal, index === collecting)}</span>
                                {goal.in_points > 0 && goal.cancelled_at === null && (
                                    <span className="max-w-xl text-sm text-zinc-600">
                                        {formatMoney(goal.in_points, goal.currency)} of what came in is points of
                                        members, which bring in no money
                                    </span>
                                )}
                                {goal.funded_at !== null && goal.cancelled_at === null && (
                                    <span className="max-w-xl text-sm text-zinc-600">{chapterNote(goal)}</span>
                                )}
                                {goal.description && (
                                    <p className="max-w-xl text-sm break-words whitespace-pre-line text-zinc-700">
                                        {goal.description}
                                    </p>
                                )}
                            </div>
                            {goals.length > 1 && (
                                <div className="flex shrink-0 gap-2">
                                    <button
                                        type="button"
                                        disabled={!canMove(index, index - 1)}
                                        onClick={() => move(index, index - 1)}
                                        className={moveButton}
                                    >
                                        Up<span className="sr-only">: move {goal.title} up</span>
                                    </button>
                                    <button
                                        type="button"
                                        disabled={!canMove(index, index + 1)}
                                        onClick={() => move(index, index + 1)}
                                        className={moveButton}
                                    >
                                        Down<span className="sr-only">: move {goal.title} down</span>
                                    </button>
                                </div>
                            )}
                        </li>
                    ))}
                </ol>
            )}
            {waiting.map((money) => (
                <p key={money.currency} className="max-w-xl text-sm text-zinc-600">
                    Readers gave {formatMoney(money.amount, money.currency)} more than your goals asked for. It counts
                    for the next goal you add.
                </p>
            ))}
            <p aria-live="polite" className="text-sm text-zinc-600">
                {message}
            </p>
            {error && (
                <p role="alert" className="text-sm text-red-700">
                    {error}
                </p>
            )}
        </AppLayout>
    );
}
