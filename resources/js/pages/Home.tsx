import { Link, usePage } from '@inertiajs/react';

import Avatar from '../components/Avatar';
import StoryList, { type StoryCard } from '../components/StoryList';
import AppLayout from '../layouts/AppLayout';

interface Props {
    writer: {
        pen_name: string;
        slug: string;
        bio: string | null;
        avatar_url: string | null;
    } | null;
    stories: StoryCard[];
}

export default function Home({ writer, stories }: Props) {
    const { name } = usePage().props;

    if (!writer) {
        return (
            <AppLayout>
                <h1 className="text-3xl font-semibold tracking-tight">{name}</h1>
                <p className="text-zinc-600">Nothing has been published here yet.</p>
            </AppLayout>
        );
    }

    return (
        <AppLayout>
            <div className="flex items-center gap-6">
                <Avatar url={writer.avatar_url} name={writer.pen_name} />
                <h1 className="text-3xl font-semibold tracking-tight">{writer.pen_name}</h1>
            </div>
            {writer.bio && <p className="whitespace-pre-line text-zinc-700">{writer.bio}</p>}
            <p>
                <Link href={`/writers/${writer.slug}`} className="text-sm font-medium underline underline-offset-4">
                    More about {writer.pen_name}
                </Link>
            </p>
            {stories.length > 0 && (
                <section aria-labelledby="stories-heading" className="flex flex-col gap-4">
                    <h2 id="stories-heading" className="text-lg font-semibold tracking-tight">
                        Stories
                    </h2>
                    <StoryList stories={stories} />
                </section>
            )}
        </AppLayout>
    );
}
