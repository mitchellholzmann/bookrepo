import { toAmountInput } from '../lib/money';
import type { PublishState } from '../lib/publishState';
import Field from './Field';
import SelectField from './SelectField';

export interface BookChapter {
    id: number;
    title: string;
    state: PublishState;
}

interface Props {
    book?: {
        title: string;
        price: number;
        first_chapter_id: number | null;
        last_chapter_id: number | null;
        on_sale: boolean;
        language: string;
    };
    /** The chapters of the story, in reading order. */
    chapters: BookChapter[];
    currency: string;
    errors: { title?: string; price?: string; first_chapter?: string; last_chapter?: string; language?: string };
}

export default function BookFields({ book, chapters, currency, errors }: Props) {
    const options = chapters.map((chapter): [string, string] => [
        String(chapter.id),
        chapter.state === 'published' ? chapter.title : `${chapter.title} (not out yet)`,
    ]);

    return (
        <>
            <Field
                label="Title"
                name="title"
                defaultValue={book?.title}
                maxLength={255}
                required
                hint="The title of the book, such as the title of the story, or the story and Volume 1."
                error={errors.title}
            />
            <Field
                label={`Price in ${currency.toUpperCase()}`}
                name="price"
                defaultValue={toAmountInput(book?.price ?? null)}
                inputMode="decimal"
                maxLength={8}
                required
                hint="What a reader pays once for the book, between 1.00 and 9,999.99."
                error={errors.price}
            />
            <SelectField
                label="Begins with"
                name="first_chapter"
                defaultValue={book?.first_chapter_id ?? ''}
                options={[['', 'The first chapter of the story'], ...options]}
                error={errors.first_chapter}
            />
            <SelectField
                label="Ends with"
                name="last_chapter"
                defaultValue={book?.last_chapter_id ?? ''}
                options={[['', 'The last chapter of the story'], ...options]}
                error={errors.last_chapter}
            />
            <p className="text-sm text-zinc-600">
                The book holds these chapters and every chapter between them, as far as they are out. A book that ends
                with the last chapter of the story also gets the chapters you add later.
            </p>
            <Field
                label="Language"
                name="language"
                defaultValue={book?.language ?? 'en'}
                maxLength={35}
                required
                hint="The code of the language the book is written in, such as en, nl, de or pt-BR. An e-reader picks its dictionary by it."
                error={errors.language}
            />
            <label className="flex items-center gap-2 text-sm">
                <input
                    type="checkbox"
                    name="on_sale"
                    value="true"
                    defaultChecked={book?.on_sale}
                    className="size-4 accent-zinc-900"
                />
                On sale
            </label>
            <p className="text-sm text-zinc-600">Readers only see a book that is on sale.</p>
        </>
    );
}
