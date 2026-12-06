import Field from './Field';

interface Props {
    points?: number;
    error?: string;
}

export default function TierPointsField({ points = 0, error }: Props) {
    return (
        <Field
            label="Points per month"
            name="points"
            type="number"
            min={0}
            max={9999}
            defaultValue={points}
            hint="Members get these points with every month they pay for. They can only put them into your chapter goals, where one point counts as 1.00. Points bring in no money, so a goal that is filled with points brings in less than its amount."
            error={error}
        />
    );
}
