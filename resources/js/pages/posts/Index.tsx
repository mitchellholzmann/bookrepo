import { Link } from '@inertiajs/react';

import PostList, { type PostLine } from '../../components/PostList';
import AppLayout from '../../layouts/AppLayout';

interface Props {
    posts: {
        data: PostLine[];
        current_page: number;
        prev_page_url: string | null;
        next_page_url: string | null;
    };
}

const pageLink = 'font-medium underline underline-offset-4';

export default function Index({ posts }: Props) {
    return (
        <AppLayout>
            <h1 className="text-3xl font-semibold tracking-tight">Blog</h1>
            {posts.data.length > 0 ? (
                <PostList posts={posts.data} />
            ) : (
                <p className="text-zinc-600">
                    {posts.current_page > 1 ? 'There are no more posts.' : 'Nothing has been posted yet.'}
                </p>
            )}
            {(posts.prev_page_url || posts.next_page_url) && (
                <nav aria-label="Pages of the blog" className="flex justify-between gap-6 text-sm">
                    {posts.prev_page_url ? (
                        <Link href={posts.prev_page_url} className={pageLink}>
                            Newer posts
                        </Link>
                    ) : (
                        <span />
                    )}
                    {posts.next_page_url && (
                        <Link href={posts.next_page_url} className={pageLink}>
                            Older posts
                        </Link>
                    )}
                </nav>
            )}
        </AppLayout>
    );
}
