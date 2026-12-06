import { Link, usePoll } from '@inertiajs/react';

import BookList, { type BookCard } from '../../components/BookList';
import Cover from '../../components/Cover';
import FollowButton from '../../components/FollowButton';
import GoalProgress from '../../components/GoalProgress';
import AppLayout from '../../layouts/AppLayout';
import { formatDate } from '../../lib/dates';
import { lockNote, type Lock } from '../../lib/locks';
import { formatMoney } from '../../lib/money';
import { storyStatusLabels, type StoryStatus } from '../../lib/storyStatus';

interface Props {
    story: {
        title: string;
        slug: string;
        synopsis: string | null;
        status: StoryStatus;
        cover_url: string | null;
    };
    writer: {
        pen_name: string;
        slug: string;
    };
    chapters: {
        id: number;
        title: string;
        published_at: string;
        lock: Lock | null;
    }[];
    following: boolean | null;
    /** The reader paid for the whole story. */
    bought: boolean;
    /** What the whole story costs, when it is sold and the reader does not have it yet. */
    offer: { price: number; currency: string } | null;
    /** The books of the story that readers can buy. */
    books: BookCard[];
    /** The chapter goal readers can give to now, when there is one. */
    goal: {
        title: string;
        description: string | null;
        target: number;
        collected: number;
        currency: string;
    } | null;
    /** How many points the reader can put into that goal. */
    points: number;
    /** The goals readers brought together, whose chapter is not out yet. */
    awaited_goals: { title: string; description: string | null }[];
}

export default function Show({
    story,
    writer,
    chapters,
    following,
    bought,
    offer,
    books,
    goal,
    points,
    awaited_goals,
}: Props) {
    // While a goal collects, what readers give shows up without loading the page again.
    usePoll(15000, { only: ['goal', 'awaited_goals'] }, { autoStart: goal !== null });

    return (
        <AppLayout>
            <div className="flex items-start gap-6">
                <Cover url={story.cover_url} className="w-32" />
                <div className="flex flex-col gap-2">
                    <h1 className="text-3xl font-semibold tracking-tight">{story.title}</h1>
                    <p className="text-sm text-zinc-600">
                        By{' '}
                        <Link
                            href={`/writers/${writer.slug}`}
                            className="font-medium text-zinc-900 underline underline-offset-4"
                        >
                            {writer.pen_name}
                        </Link>
                    </p>
                    <p className="text-sm text-zinc-600">{storyStatusLabels[story.status]}</p>
                    <div className="mt-2 flex flex-wrap items-center gap-4">
                        <Link
                            href={`/stories/${story.slug}/chapters/${chapters[0].id}`}
                            className="rounded-md bg-zinc-900 px-4 py-2 text-sm font-medium text-white outline-offset-2 hover:bg-zinc-700 focus-visible:outline-2 focus-visible:outline-zinc-900"
                        >
                            Start reading
                        </Link>
                        <FollowButton story={story.slug} following={following} />
                    </div>
                </div>
            </div>
            {story.synopsis && <p className="whitespace-pre-line text-zinc-700">{story.synopsis}</p>}
            {goal && (
                <section
                    aria-labelledby="goal-heading"
                    className="flex flex-col gap-3 rounded-lg border border-zinc-200 bg-white p-4"
                >
                    <div className="flex flex-col gap-1">
                        <p className="text-sm text-zinc-600">Chapter goal</p>
                        <h2 id="goal-heading" className="text-lg font-semibold tracking-tight">
                            {goal.title}
                        </h2>
                    </div>
                    {goal.description && (
                        <p className="max-w-xl text-sm break-words whitespace-pre-line text-zinc-700">
                            {goal.description}
                        </p>
                    )}
                    <GoalProgress
                        label={`Progress of ${goal.title}`}
                        collected={goal.collected}
                        target={goal.target}
                        currency={goal.currency}
                    />
                    <div className="flex flex-wrap items-center gap-4">
                        <Link
                            href={`/stories/${story.slug}/contributions/create`}
                            className="rounded-md border border-zinc-900 px-4 py-2 text-sm font-medium outline-offset-2 hover:bg-zinc-100 focus-visible:outline-2 focus-visible:outline-zinc-900"
                        >
                            Contribute
                        </Link>
                        {points > 0 && (
                            <Link
                                href={`/stories/${story.slug}/points/create`}
                                className="text-sm font-medium text-zinc-900 underline underline-offset-4"
                            >
                                Use your {points === 1 ? 'point' : `${points} points`}
                            </Link>
                        )}
                    </div>
                </section>
            )}
            {awaited_goals.length > 0 && (
                <section aria-labelledby="awaited-heading" className="flex flex-col gap-3">
                    <h2 id="awaited-heading" className="text-lg font-semibold tracking-tight">
                        Funded by readers, in progress
                    </h2>
                    <p className="text-sm text-zinc-600">
                        Readers brought the amount for these together. {writer.pen_name} is working on them.
                    </p>
                    <ul className="divide-y divide-zinc-200 rounded-lg border border-zinc-200 bg-white">
                        {awaited_goals.map((awaited, index) => (
                            <li key={index} className="flex flex-col gap-1 px-4 py-3">
                                <span className="font-medium">{awaited.title}</span>
                                {awaited.description && (
                                    <p className="max-w-xl text-sm break-words whitespace-pre-line text-zinc-700">
                                        {awaited.description}
                                    </p>
                                )}
                            </li>
                        ))}
                    </ul>
                </section>
            )}
            <section aria-labelledby="chapters-heading" className="flex flex-col gap-4">
                <h2 id="chapters-heading" className="text-lg font-semibold tracking-tight">
                    Chapters
                </h2>
                {bought && (
                    <p className="text-sm text-zinc-600">
                        You bought this story. Every chapter opens to you as soon as it is out.
                    </p>
                )}
                {offer && (
                    <p className="text-sm text-zinc-600">
                        Pay once and read every chapter as soon as it is out, also the ones that are still to come.{' '}
                        <Link
                            href={`/stories/${story.slug}/purchase/create`}
                            className="font-medium text-zinc-900 underline underline-offset-4"
                        >
                            Buy the whole story for {formatMoney(offer.price, offer.currency)}
                        </Link>
                    </p>
                )}
                <ol className="divide-y divide-zinc-200 rounded-lg border border-zinc-200 bg-white">
                    {chapters.map((chapter, index) => (
                        <li key={chapter.id} className="flex items-baseline gap-4 px-4 py-3">
                            <span className="w-6 shrink-0 text-right text-sm text-zinc-500 tabular-nums">
                                {index + 1}
                            </span>
                            <Link
                                href={`/stories/${story.slug}/chapters/${chapter.id}`}
                                className="min-w-0 flex-1 font-medium underline-offset-4 hover:underline"
                            >
                                {chapter.title}
                            </Link>
                            {chapter.lock ? (
                                <span className="shrink-0 text-sm text-zinc-600">{lockNote(chapter.lock)}</span>
                            ) : (
                                <time dateTime={chapter.published_at} className="shrink-0 text-sm text-zinc-600">
                                    {formatDate(chapter.published_at)}
                                </time>
                            )}
                        </li>
                    ))}
                </ol>
            </section>
            {books.length > 0 && (
                <section aria-labelledby="books-heading" className="flex flex-col gap-4">
                    <h2 id="books-heading" className="text-lg font-semibold tracking-tight">
                        As a book
                    </h2>
                    <p className="text-sm text-zinc-600">
                        This story as an EPUB file for an e-reader or a reading app, to buy once and keep.
                    </p>
                    <BookList books={books} />
                </section>
            )}
        </AppLayout>
    );
}
