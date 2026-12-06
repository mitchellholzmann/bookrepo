interface Props {
    /** Where the file is downloaded. */
    action: string;
    /** How many chapters in the book are out. */
    chaptersOut: number;
}

export default function BookFileForm({ action, chaptersOut }: Props) {
    return (
        <section aria-labelledby="file-heading" className="flex max-w-xl flex-col gap-3">
            <h2 id="file-heading" className="text-lg font-semibold tracking-tight">
                The file
            </h2>
            <p className="text-sm text-zinc-600">
                Readers get an EPUB file that is made from the chapters in the book that are out, with the title and the
                cover of the book. It always has the chapters as they are now.
                {chaptersOut === 0 && ' No chapter in this book is out yet, so the file is still empty.'}
            </p>
            <p className="text-sm">
                <a href={action} className="font-medium underline underline-offset-4">
                    Download the file
                </a>
            </p>
        </section>
    );
}
