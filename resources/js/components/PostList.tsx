import { Link } from '@inertiajs/react';

import { formatDate } from '../lib/dates';

export interface PostLine {
    title: string;
    slug: string;
    published_at: string;
    /** The tier the post is kept for. */
    tier: string | null;
}

export default function PostList({ posts }: { posts: PostLine[] }) {
    return (
        <ul className="divide-y divide-zinc-200 rounded-lg border border-zinc-200 bg-white">
            {posts.map((post) => (
                <li key={post.slug} className="flex items-baseline gap-4 px-4 py-3">
                    <div className="flex min-w-0 flex-1 flex-col">
                        <Link
                            href={`/blog/${post.slug}`}
                            className="self-start font-medium underline-offset-4 hover:underline"
                        >
                            {post.title}
                        </Link>
                        {post.tier && <span className="text-sm text-zinc-600">For the tier {post.tier}</span>}
                    </div>
                    <time dateTime={post.published_at} className="shrink-0 text-sm text-zinc-600">
                        {formatDate(post.published_at)}
                    </time>
                </li>
            ))}
        </ul>
    );
}
