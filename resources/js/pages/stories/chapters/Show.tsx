import { Link } from '@inertiajs/react';

import AppLayout from '../../../layouts/AppLayout';

interface Neighbour {
    id: number;
    title: string;
}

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
            <nav aria-label="Chapters" className="flex justify-between gap-6 border-t border-zinc-200 pt-6 text-sm">
                {previous ? <NeighbourLink story={story.slug} chapter={previous} label="Previous" /> : <span />}
                {next && <NeighbourLink story={story.slug} chapter={next} label="Next" align="end" />}
            </nav>
        </AppLayout>
    );
}

interface NeighbourLinkProps {
    story: string;
    chapter: Neighbour;
    label: string;
    align?: 'start' | 'end';
}

function NeighbourLink({ story, chapter, label, align = 'start' }: NeighbourLinkProps) {
    return (
        <Link
            href={`/stories/${story}/chapters/${chapter.id}`}
            className={`group flex max-w-[45%] flex-col gap-0.5 ${align === 'end' ? 'items-end text-right' : 'items-start'}`}
        >
            <span className="text-zinc-600">{label}</span>
            <span className="font-medium underline-offset-4 group-hover:underline">{chapter.title}</span>
        </Link>
    );
}
