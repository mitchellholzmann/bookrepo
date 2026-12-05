import { Form, Link } from '@inertiajs/react';

import Field from '../../components/Field';
import SubmitButton from '../../components/SubmitButton';
import TextAreaField from '../../components/TextAreaField';
import AppLayout from '../../layouts/AppLayout';

interface Props {
    writer: {
        pen_name: string;
        slug: string;
        bio: string | null;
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
