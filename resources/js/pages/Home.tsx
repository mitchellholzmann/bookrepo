import { Link, usePage } from '@inertiajs/react';

import Avatar from '../components/Avatar';
import PostList, { type PostLine } from '../components/PostList';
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
    posts: PostLine[];
}

export default function Home({ writer, stories, posts }: Props) {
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
            {posts.length > 0 && (
                <section aria-labelledby="posts-heading" className="flex flex-col gap-4">
                    <h2 id="posts-heading" className="text-lg font-semibold tracking-tight">
                        From the blog
                    </h2>
                    <PostList posts={posts} />
                    <p>
                        <Link href="/blog" className="text-sm font-medium underline underline-offset-4">
                            All posts
                        </Link>
                    </p>
                </section>
            )}
        </AppLayout>
    );
}
