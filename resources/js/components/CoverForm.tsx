import { Form } from '@inertiajs/react';

import Cover from './Cover';
import SubmitButton from './SubmitButton';

interface Props {
    /** Where a new cover is sent to, and where the cover is removed. */
    action: string;
    url: string | null;
}

export default function CoverForm({ action, url }: Props) {
    return (
        <section aria-labelledby="cover-heading" className="flex max-w-xl items-start gap-6">
            <Cover url={url} emptyText="No cover" />
            <div className="flex flex-col gap-3">
                <Form action={action} method="post" resetOnSuccess className="flex flex-col gap-3">
                    {({ errors, processing }) => (
                        <>
                            <label id="cover-heading" htmlFor="cover" className="text-sm font-medium">
                                Cover
                            </label>
                            <input
                                id="cover"
                                name="cover"
                                type="file"
                                accept="image/jpeg,image/png"
                                required
                                aria-invalid={errors.cover ? true : undefined}
                                aria-describedby={errors.cover ? 'cover-hint cover-error' : 'cover-hint'}
                                className="text-sm file:mr-3 file:rounded-md file:border file:border-zinc-300 file:bg-white file:px-3 file:py-1.5 file:text-sm file:font-medium"
                            />
                            <p id="cover-hint" className="text-sm text-zinc-600">
                                A JPEG or PNG image of at most 4 MB. It is cropped to an upright shape, two wide by
                                three high.
                            </p>
                            {errors.cover && (
                                <p id="cover-error" className="text-sm text-red-700">
                                    {errors.cover}
                                </p>
                            )}
                            <SubmitButton processing={processing}>Upload</SubmitButton>
                        </>
                    )}
                </Form>
                {url && (
                    <Form action={action} method="delete">
                        {({ processing }) => (
                            <button
                                type="submit"
                                disabled={processing}
                                className="cursor-pointer text-sm text-zinc-600 underline underline-offset-4 hover:text-zinc-900 disabled:opacity-60"
                            >
                                Remove cover
                            </button>
                        )}
                    </Form>
                )}
            </div>
        </section>
    );
}
