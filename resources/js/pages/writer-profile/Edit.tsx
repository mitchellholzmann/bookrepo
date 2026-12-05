import { Form, Link } from '@inertiajs/react';

import Avatar from '../../components/Avatar';
import Field from '../../components/Field';
import SubmitButton from '../../components/SubmitButton';
import TextAreaField from '../../components/TextAreaField';
import AppLayout from '../../layouts/AppLayout';

interface Props {
    writer: {
        pen_name: string;
        slug: string;
        bio: string | null;
        avatar_url: string | null;
    };
}

export default function Edit({ writer }: Props) {
    return (
        <AppLayout>
            <h1 className="text-3xl font-semibold tracking-tight">Writer profile</h1>
            <p className="text-zinc-600">
                This is what readers see on{' '}
                <Link
                    href={`/writers/${writer.slug}`}
                    className="font-medium text-zinc-900 underline underline-offset-4"
                >
                    your page
                </Link>
                .
            </p>
            <section aria-labelledby="avatar-heading" className="flex max-w-xl items-start gap-6">
                <Avatar url={writer.avatar_url} name={writer.pen_name} />
                <div className="flex flex-col gap-3">
                    <Form action="/writer-profile/avatar" method="post" resetOnSuccess className="flex flex-col gap-3">
                        {({ errors, processing }) => (
                            <>
                                <label id="avatar-heading" htmlFor="avatar" className="text-sm font-medium">
                                    Avatar
                                </label>
                                <input
                                    id="avatar"
                                    name="avatar"
                                    type="file"
                                    accept="image/jpeg,image/png"
                                    required
                                    aria-invalid={errors.avatar ? true : undefined}
                                    aria-describedby={errors.avatar ? 'avatar-hint avatar-error' : 'avatar-hint'}
                                    className="text-sm file:mr-3 file:rounded-md file:border file:border-zinc-300 file:bg-white file:px-3 file:py-1.5 file:text-sm file:font-medium"
                                />
                                <p id="avatar-hint" className="text-sm text-zinc-600">
                                    A JPEG or PNG image of at most 4 MB. It is cropped to a square.
                                </p>
                                {errors.avatar && (
                                    <p id="avatar-error" className="text-sm text-red-700">
                                        {errors.avatar}
                                    </p>
                                )}
                                <SubmitButton processing={processing}>Upload</SubmitButton>
                            </>
                        )}
                    </Form>
                    {writer.avatar_url && (
                        <Form action="/writer-profile/avatar" method="delete">
                            {({ processing }) => (
                                <button
                                    type="submit"
                                    disabled={processing}
                                    className="cursor-pointer text-sm text-zinc-600 underline underline-offset-4 hover:text-zinc-900 disabled:opacity-60"
                                >
                                    Remove avatar
                                </button>
                            )}
                        </Form>
                    )}
                </div>
            </section>
            <Form action="/writer-profile" method="put" className="flex max-w-xl flex-col gap-4">
                {({ errors, processing }) => (
                    <>
                        <Field
                            label="Pen name"
                            name="pen_name"
                            defaultValue={writer.pen_name}
                            maxLength={255}
                            required
                            error={errors.pen_name}
                        />
                        <TextAreaField
                            label="Bio"
                            name="bio"
                            defaultValue={writer.bio ?? ''}
                            maxLength={2000}
                            rows={8}
                            error={errors.bio}
                        />
                        <SubmitButton processing={processing}>Save</SubmitButton>
                    </>
                )}
            </Form>
        </AppLayout>
    );
}
