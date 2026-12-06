import { Link } from '@inertiajs/react';

import Cover from '../../../components/Cover';
import AppLayout from '../../../layouts/AppLayout';
import { storyStatusLabels, type StoryStatus } from '../../../lib/storyStatus';

interface Props {
    story: {
        id: number;
        title: string;
        status: StoryStatus;
        cover_url: string | null;
    };
    chapters: {
        id: number;
        title: string;
    }[];
}

export default function Show({ story, chapters }: Props) {
    return (
        <AppLayout>
            <p className="text-sm">
                <Link
                    href="/writing/stories"
                    className="text-zinc-600 underline underline-offset-4 hover:text-zinc-900"
                >
                    All stories
                </Link>
            </p>
            <div className="flex items-start gap-6">
                <Cover url={story.cover_url} className="w-24" />
                <div className="flex flex-col gap-2">
                    <h1 className="text-3xl font-semibold tracking-tight">{story.title}</h1>
                    <p className="text-sm text-zinc-600">{storyStatusLabels[story.status]}</p>
                    <p className="text-sm">
                        <Link
                            href={`/writing/stories/${story.id}/edit`}
                            className="font-medium underline underline-offset-4"
                        >
                            Title, synopsis, status and cover
                        </Link>
                    </p>
                </div>
            </div>
            <section aria-labelledby="chapters-heading" className="flex flex-col gap-4">
                <div className="flex items-center justify-between gap-6">
                    <h2 id="chapters-heading" className="text-lg font-semibold tracking-tight">
                        Chapters
                    </h2>
                    <Link
                        href={`/writing/stories/${story.id}/chapters/create`}
                        className="rounded-md bg-zinc-900 px-4 py-2 text-sm font-medium text-white outline-offset-2 hover:bg-zinc-700 focus-visible:outline-2 focus-visible:outline-zinc-900"
                    >
                        New chapter
                    </Link>
                </div>
                {chapters.length === 0 ? (
                    <p className="text-zinc-600">This story has no chapters yet.</p>
                ) : (
                    <ol className="divide-y divide-zinc-200 rounded-lg border border-zinc-200 bg-white">
                        {chapters.map((chapter, index) => (
                            <li key={chapter.id} className="flex items-center gap-4 px-4 py-3">
                                <span className="w-6 shrink-0 text-right text-sm text-zinc-500 tabular-nums">
                                    {index + 1}
                                </span>
                                <Link
                                    href={`/writing/stories/${story.id}/chapters/${chapter.id}/edit`}
                                    className="font-medium underline-offset-4 hover:underline"
                                >
                                    {chapter.title}
                                </Link>
                            </li>
                        ))}
                    </ol>
                )}
            </section>
        </AppLayout>
    );
}
