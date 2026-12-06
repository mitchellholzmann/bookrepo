import { Link } from '@inertiajs/react';

import AppLayout from '../../layouts/AppLayout';
import { formatDate } from '../../lib/dates';
import { formatPoints } from '../../lib/points';

interface Line {
    /** Points that ran out before they were used are `expired`. */
    kind: 'earned' | 'taken_back' | 'spent' | 'returned' | 'expired';
    /** Above zero for points that came in, below zero for points that went. */
    amount: number;
    at: string;
    /** When points that came in run out, as long as some of them are left. */
    use_before: string | null;
    /** The goal the points went into or came back from, and the story it is of. Empty once that goal is deleted. */
    goal: string | null;
    story: string | null;
}

interface Writer {
    pen_name: string;
    slug: string | null;
    balance: number;
    /** The points that run out first, and when. */
    expiring: { points: number; at: string } | null;
    lines: Line[];
}

/** Why points came or went. */
function reason(line: Line) {
    switch (line.kind) {
        case 'earned':
            return 'For a month of your membership that you paid for';
        case 'taken_back':
            return 'Taken back, because the payment for that month was refunded';
        case 'spent':
            return line.goal === null
                ? 'Put into a chapter goal'
                : `Put into the chapter goal ${line.goal} of ${line.story}`;
        case 'returned':
            return line.goal === null
                ? 'Back from a chapter goal that was cancelled'
                : `Back from the chapter goal ${line.goal} of ${line.story}, which was cancelled`;
        case 'expired':
            return 'Not used in time';
    }
}

export default function Index({ writers }: { writers: Writer[] }) {
    return (
        <AppLayout>
            <p className="text-sm">
                <Link href="/support" className="text-zinc-600 underline underline-offset-4 hover:text-zinc-900">
                    Your support
                </Link>
            </p>
            <h1 className="text-3xl font-semibold tracking-tight">Your points</h1>
            <p className="max-w-xl text-zinc-600">
                Some tiers come with points for every month you pay for. Points fill the chapter goals of the writer
                they came from, where one point counts as 1.00. Points you do not use are gone after three months.
            </p>
            {writers.length === 0 && (
                <p className="text-zinc-600">
                    You have no points. The page of a writer shows which tiers come with points.
                </p>
            )}
            {writers.map((writer) => (
                <section key={writer.pen_name} className="flex flex-col gap-3">
                    <h2 className="text-lg font-semibold tracking-tight">
                        {writer.slug ? (
                            <Link href={`/writers/${writer.slug}`} className="underline-offset-4 hover:underline">
                                {writer.pen_name}
                            </Link>
                        ) : (
                            writer.pen_name
                        )}
                    </h2>
                    <p className="text-zinc-700">
                        {writer.balance > 0
                            ? `You have ${formatPoints(writer.balance)} to use.`
                            : 'You have no points to use.'}
                        {writer.expiring &&
                            (writer.expiring.points === writer.balance
                                ? ` Use them before ${formatDate(writer.expiring.at)}.`
                                : ` Use ${writer.expiring.points} of them before ${formatDate(writer.expiring.at)}.`)}
                    </p>
                    <ul className="divide-y divide-zinc-200 rounded-lg border border-zinc-200 bg-white">
                        {writer.lines.map((line, index) => (
                            <li key={index} className="flex items-center justify-between gap-4 px-4 py-3">
                                <div className="flex min-w-0 flex-col">
                                    <span>{reason(line)}</span>
                                    <span className="text-sm text-zinc-600">
                                        {formatDate(line.at)}
                                        {line.use_before && `, to use before ${formatDate(line.use_before)}`}
                                    </span>
                                </div>
                                <span className="shrink-0 font-medium tabular-nums">
                                    {line.amount > 0 ? `+${line.amount}` : line.amount}
                                </span>
                            </li>
                        ))}
                    </ul>
                </section>
            ))}
        </AppLayout>
    );
}
