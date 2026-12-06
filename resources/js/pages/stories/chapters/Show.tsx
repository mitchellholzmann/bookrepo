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
    /** The readers who brought the chapter together, when it came from a chapter goal. */
    credits: { names: string[]; unnamed: number } | null;
    previous: Neighbour | null;
    next: Neighbour | null;
}

export default function Show({ story, chapter, credits, previous, next }: Props) {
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
            {credits && (
                <section
                    aria-labelledby="credits-heading"
                    className="flex flex-col gap-2 rounded-lg border border-zinc-200 bg-white p-4"
                >
                    <h2 id="credits-heading" className="text-lg font-semibold tracking-tight">
                        Funded by readers
                    </h2>
                    <p className="text-sm text-zinc-600">
                        Readers brought this chapter together through a chapter goal.
                        {credits.names.length > 0 && ' Thank you:'}
                    </p>
                    {credits.names.length > 0 && (
                        <ul className="flex flex-wrap gap-x-4 gap-y-1 text-sm">
                            {credits.names.map((name, index) => (
                                <li key={index} className="break-words">
                                    {name}
                                </li>
                            ))}
                        </ul>
                    )}
                    {credits.unnamed > 0 && credits.names.length > 0 && (
                        <p className="text-sm text-zinc-600">
                            And {credits.unnamed} more {credits.unnamed === 1 ? 'reader' : 'readers'} who gave without a
                            name.
                        </p>
                    )}
                </section>
            )}
            <ChapterNav story={story.slug} previous={previous} next={next} />
        </AppLayout>
    );
}
