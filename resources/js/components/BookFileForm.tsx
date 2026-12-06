import { Form } from '@inertiajs/react';

import SubmitButton from './SubmitButton';

interface Props {
    /** Where the file is downloaded, where a file of the writer is sent to, and where it is removed. */
    action: string;
    /** The writer uploaded a file of their own. */
    ownFile: boolean;
    /** How many chapters in the book are out. */
    chaptersOut: number;
}

export default function BookFileForm({ action, ownFile, chaptersOut }: Props) {
    return (
        <section aria-labelledby="file-heading" className="flex max-w-xl flex-col gap-3">
            <h2 id="file-heading" className="text-lg font-semibold tracking-tight">
                The file
            </h2>
            <p className="text-sm text-zinc-600">
                {ownFile
                    ? 'Readers get the EPUB file you uploaded.'
                    : 'Readers get an EPUB file that is made from the chapters in the book that are out, with the title and the cover of the book. It always has the chapters as they are now.'}
                {!ownFile && chaptersOut === 0 && ' No chapter in this book is out yet, so the file is still empty.'}
            </p>
            <p className="text-sm">
                <a href={action} className="font-medium underline underline-offset-4">
                    Download the file
                </a>
            </p>
            <Form action={action} method="post" resetOnSuccess className="flex flex-col gap-3">
                {({ errors, processing }) => (
                    <>
                        <label htmlFor="file" className="text-sm font-medium">
                            {ownFile ? 'Another file of your own' : 'A file of your own'}
                        </label>
                        <input
                            id="file"
                            name="file"
                            type="file"
                            accept=".epub,application/epub+zip"
                            required
                            aria-invalid={errors.file ? true : undefined}
                            aria-describedby={errors.file ? 'file-hint file-error' : 'file-hint'}
                            className="text-sm file:mr-3 file:rounded-md file:border file:border-zinc-300 file:bg-white file:px-3 file:py-1.5 file:text-sm file:font-medium"
                        />
                        <p id="file-hint" className="text-sm text-zinc-600">
                            An EPUB file of at most 10 MB that you made yourself. Readers get it in place of the file
                            that is made from the chapters. The chapters in the book still say what a buyer can read on
                            the site.
                        </p>
                        {errors.file && (
                            <p id="file-error" className="text-sm text-red-700">
                                {errors.file}
                            </p>
                        )}
                        <SubmitButton processing={processing}>Upload</SubmitButton>
                    </>
                )}
            </Form>
            {ownFile && (
                <Form action={action} method="delete">
                    {({ processing }) => (
                        <button
                            type="submit"
                            disabled={processing}
                            className="cursor-pointer text-sm text-zinc-600 underline underline-offset-4 hover:text-zinc-900 disabled:opacity-60"
                        >
                            Remove your file
                        </button>
                    )}
                </Form>
            )}
        </section>
    );
}
