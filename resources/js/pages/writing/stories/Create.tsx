import { Form } from '@inertiajs/react';

import Field from '../../../components/Field';
import SubmitButton from '../../../components/SubmitButton';
import TextAreaField from '../../../components/TextAreaField';
import AppLayout from '../../../layouts/AppLayout';

export default function Create() {
    return (
        <AppLayout>
            <h1 className="text-3xl font-semibold tracking-tight">New story</h1>
            <Form action="/writing/stories" method="post" className="flex max-w-xl flex-col gap-4">
                {({ errors, processing }) => (
                    <>
                        <Field label="Title" name="title" maxLength={255} required error={errors.title} />
                        <TextAreaField
                            label="Synopsis"
                            name="synopsis"
                            maxLength={2000}
                            rows={8}
                            error={errors.synopsis}
                        />
                        <SubmitButton processing={processing}>Create story</SubmitButton>
                    </>
                )}
            </Form>
        </AppLayout>
    );
}
