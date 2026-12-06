import { Link } from '@inertiajs/react';

import type { ChapterAccess } from '../../../components/ChapterAccessField';
import ChapterList from '../../../components/ChapterList';
import Cover from '../../../components/Cover';
import AppLayout from '../../../layouts/AppLayout';
import type { PublishState } from '../../../lib/publishState';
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
        state: PublishState;
        published_at: string | null;
        access: ChapterAccess;
        minimum_tier: string | null;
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
                    <p className="text-sm">
                        <Link
                            href={`/writing/stories/${story.id}/release/edit`}
                            className="font-medium underline underline-offset-4"
                        >
                            Early access
                        </Link>
                    </p>
                    <p className="text-sm">
                        <Link
                            href={`/writing/stories/${story.id}/goals`}
                            className="font-medium underline underline-offset-4"
                        >
                            Chapter goals
                        </Link>
                    </p>
                    <p className="text-sm">
                        <Link
                            href={`/writing/stories/${story.id}/books`}
                            className="font-medium underline underline-offset-4"
                        >
                            Books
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
                    <ChapterList storyId={story.id} chapters={chapters} />
                )}
            </section>
        </AppLayout>
    );
}
