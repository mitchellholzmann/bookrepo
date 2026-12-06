import { Link } from '@inertiajs/react';

import { storyStatusLabels, type StoryStatus } from '../lib/storyStatus';
import Cover from './Cover';

export interface StoryCard {
    title: string;
    slug: string;
    synopsis: string | null;
    status: StoryStatus;
    cover_url: string | null;
}

export default function StoryList({ stories }: { stories: StoryCard[] }) {
    return (
        <ul className="flex flex-col gap-6">
            {stories.map((story) => (
                <li key={story.slug} className="flex items-start gap-5">
                    <Cover url={story.cover_url} className="w-20" />
                    <div className="flex min-w-0 flex-col gap-1">
                        <Link
                            href={`/stories/${story.slug}`}
                            className="self-start text-lg font-semibold tracking-tight underline-offset-4 hover:underline"
                        >
                            {story.title}
                        </Link>
                        <p className="text-sm text-zinc-600">{storyStatusLabels[story.status]}</p>
                        {story.synopsis && <p className="line-clamp-3 text-zinc-700">{story.synopsis}</p>}
                    </div>
                </li>
            ))}
        </ul>
    );
}
