import { Link } from '@inertiajs/react';

import { formatDate } from '../lib/dates';

export interface PostLine {
    title: string;
    slug: string;
    published_at: string;
}

export default function PostList({ posts }: { posts: PostLine[] }) {
    return (
        <ul className="divide-y divide-zinc-200 rounded-lg border border-zinc-200 bg-white">
            {posts.map((post) => (
                <li key={post.slug} className="flex items-baseline gap-4 px-4 py-3">
                    <Link
                        href={`/blog/${post.slug}`}
                        className="min-w-0 flex-1 font-medium underline-offset-4 hover:underline"
                    >
                        {post.title}
                    </Link>
                    <time dateTime={post.published_at} className="shrink-0 text-sm text-zinc-600">
                        {formatDate(post.published_at)}
                    </time>
                </li>
            ))}
        </ul>
    );
}
