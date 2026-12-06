import { Link, router } from '@inertiajs/react';
import { useState } from 'react';

import AppLayout from '../../../layouts/AppLayout';
import { formatMoney } from '../../../lib/money';

interface Goal {
    id: number;
    title: string;
    description: string | null;
    target: number;
    minimum: number;
    currency: string;
}

interface Props {
    story: { id: number; title: string };
    goals: Goal[];
}

const moveButton =
    'cursor-pointer rounded-md border border-zinc-300 px-2 py-1 text-sm outline-offset-2 hover:bg-zinc-100 focus-visible:outline-2 focus-visible:outline-zinc-900 disabled:cursor-default disabled:opacity-40 disabled:hover:bg-transparent';

export default function Index({ story, goals }: Props) {
    const [message, setMessage] = useState('');
    const [error, setError] = useState('');
    const base = `/writing/stories/${story.id}`;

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
                collects, and the next one starts when it is reached.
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
                                    {index === 0 && '. First in the queue'}
                                </span>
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
                                        disabled={index === 0}
                                        onClick={() => move(index, index - 1)}
                                        className={moveButton}
                                    >
                                        Up<span className="sr-only">: move {goal.title} up</span>
                                    </button>
                                    <button
                                        type="button"
                                        disabled={index === goals.length - 1}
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
