import { Link } from '@inertiajs/react';

import AppLayout from '../../layouts/AppLayout';
import { formatDate } from '../../lib/dates';

interface Props {
    post: {
        title: string;
        body: string;
        published_at: string;
    };
    writer: {
        pen_name: string;
        slug: string;
    };
}

export default function Show({ post, writer }: Props) {
    return (
        <AppLayout>
            <p className="text-sm">
                <Link href="/blog" className="text-zinc-600 underline underline-offset-4 hover:text-zinc-900">
                    Blog
                </Link>
            </p>
            <article className="flex flex-col gap-8">
                <header className="flex flex-col gap-2">
                    <h1 className="text-3xl font-semibold tracking-tight">{post.title}</h1>
                    <p className="text-sm text-zinc-600">
                        <time dateTime={post.published_at}>{formatDate(post.published_at)}</time>, by{' '}
                        <Link
                            href={`/writers/${writer.slug}`}
                            className="font-medium text-zinc-900 underline underline-offset-4"
                        >
                            {writer.pen_name}
                        </Link>
                    </p>
                </header>
                {/* The text was cleaned on the server when the writer saved it. */}
                <div className="rich-text text-lg" dangerouslySetInnerHTML={{ __html: post.body }} />
            </article>
        </AppLayout>
    );
}
