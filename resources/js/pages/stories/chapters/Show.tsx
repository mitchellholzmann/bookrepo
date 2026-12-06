import { Link } from '@inertiajs/react';

import ChapterNav, { type Neighbour } from '../../../components/ChapterNav';
import AppLayout from '../../../layouts/AppLayout';

interface Props {
    story: {
        title: string;
        slug: string;
    };
    chapter: {
        number: number;
        title: string;
        body: string;
    };
    previous: Neighbour | null;
    next: Neighbour | null;
}

export default function Show({ story, chapter, previous, next }: Props) {
    return (
        <AppLayout>
            <p className="text-sm">
                <Link
                    href={`/stories/${story.slug}`}
                    className="text-zinc-600 underline underline-offset-4 hover:text-zinc-900"
                >
                    {story.title}
                </Link>
            </p>
            <article className="flex flex-col gap-8">
                <header className="flex flex-col gap-1">
                    <p className="text-sm text-zinc-600">Chapter {chapter.number}</p>
                    <h1 className="text-3xl font-semibold tracking-tight">{chapter.title}</h1>
                </header>
                {/* The text was cleaned on the server when the writer saved it. */}
                <div className="rich-text text-lg" dangerouslySetInnerHTML={{ __html: chapter.body }} />
            </article>
            <ChapterNav story={story.slug} previous={previous} next={next} />
        </AppLayout>
    );
}
