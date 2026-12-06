import { Link } from '@inertiajs/react';

import AppLayout from '../../../layouts/AppLayout';
import { publishStateLabel, type PublishState } from '../../../lib/publishState';

interface Props {
    posts: {
        id: number;
        title: string;
        state: PublishState;
        published_at: string | null;
        minimum_tier: string | null;
    }[];
}

export default function Index({ posts }: Props) {
    return (
        <AppLayout>
            <div className="flex items-center justify-between gap-6">
                <h1 className="text-3xl font-semibold tracking-tight">Blog</h1>
                <Link
                    href="/writing/posts/create"
                    className="rounded-md bg-zinc-900 px-4 py-2 text-sm font-medium text-white outline-offset-2 hover:bg-zinc-700 focus-visible:outline-2 focus-visible:outline-zinc-900"
                >
                    New post
                </Link>
            </div>
            {posts.length === 0 ? (
                <p className="text-zinc-600">You have no blog posts yet.</p>
            ) : (
                <ul className="divide-y divide-zinc-200 rounded-lg border border-zinc-200 bg-white">
                    {posts.map((post) => (
                        <li key={post.id} className="flex flex-col px-4 py-3">
                            <Link
                                href={`/writing/posts/${post.id}/edit`}
                                className="self-start font-medium underline-offset-4 hover:underline"
                            >
                                {post.title}
                            </Link>
                            <span className="text-sm text-zinc-600">
                                {publishStateLabel(post.state, post.published_at)}
                                {post.minimum_tier && `, for the tier ${post.minimum_tier}`}
                            </span>
                        </li>
                    ))}
                </ul>
            )}
        </AppLayout>
    );
}
