import { Link } from '@inertiajs/react';

import Cover from '../../../components/Cover';
import AppLayout from '../../../layouts/AppLayout';
import { storyStatusLabels, type StoryStatus } from '../../../lib/storyStatus';

interface Props {
    stories: {
        id: number;
        title: string;
        status: StoryStatus;
        cover_url: string | null;
    }[];
}

export default function Index({ stories }: Props) {
    return (
        <AppLayout>
            <div className="flex items-center justify-between gap-6">
                <h1 className="text-3xl font-semibold tracking-tight">Stories</h1>
                <Link
                    href="/writing/stories/create"
                    className="rounded-md bg-zinc-900 px-4 py-2 text-sm font-medium text-white outline-offset-2 hover:bg-zinc-700 focus-visible:outline-2 focus-visible:outline-zinc-900"
                >
                    New story
                </Link>
            </div>
            {stories.length === 0 ? (
                <p className="text-zinc-600">You have no stories yet.</p>
            ) : (
                <ul className="divide-y divide-zinc-200 rounded-lg border border-zinc-200 bg-white">
                    {stories.map((story) => (
                        <li key={story.id} className="flex items-center gap-4 px-4 py-3">
                            <Cover url={story.cover_url} className="w-10" />
                            <Link
                                href={`/writing/stories/${story.id}/edit`}
                                className="grow font-medium underline-offset-4 hover:underline"
                            >
                                {story.title}
                            </Link>
                            <span className="shrink-0 text-sm text-zinc-600">{storyStatusLabels[story.status]}</span>
                        </li>
                    ))}
                </ul>
            )}
        </AppLayout>
    );
}
