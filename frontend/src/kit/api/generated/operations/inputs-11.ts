/** Generated native operation input contracts; do not edit. */
/** Native input DTOs; opaque JSON fields remain explicit. */
import type { JsonValue } from "./value";
export interface Inputs11 {
  "knowledge.goal.close": { approve?: boolean; id?: string; revision?: number };
  "knowledge.experiments": JsonValue;
  "knowledge.experiment.create": {
    approve?: boolean;
    design?: JsonValue;
    goalId?: string;
  };
  "knowledge.experiment.start": {
    approvalDigest?: string;
    approve?: boolean;
    id?: string;
    revision?: number;
  };
  "knowledge.experiment.stop": {
    approve?: boolean;
    id?: string;
    revision?: number;
  };
  "knowledge.experiment.finish": {
    approve?: boolean;
    id?: string;
    revision?: number;
  };
  "knowledge.experiment.suggest": { goalId?: string };
  "knowledge.experiment.publish": {
    approvalDigest?: string;
    approve?: boolean;
    id?: string;
    revision?: number;
  };
  "knowledge.experiment.report": { id?: string };
  "catalog.facts": { productId?: string };
  "knowledge.autonomy.apply": { taskId?: string };
  "knowledge.autonomy.revert": {
    approve?: boolean;
    productId?: string;
    taskId?: string;
  };
}
