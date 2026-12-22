/** Generated native operation input contracts; do not edit. */
/** Native input DTOs; opaque JSON fields remain explicit. */
import type { JsonValue } from "./value";
export interface Inputs10 {
  "knowledge.behavior": { days?: number; salesChannelId?: string };
  "knowledge.behavior.journey": { session?: string };
  "knowledge.experiments": JsonValue;
  "knowledge.experiment.create": { approve?: boolean; design?: JsonValue };
  "knowledge.experiment.start": {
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
  "knowledge.experiment.suggest": JsonValue;
  "knowledge.experiment.report": { id?: string };
  "catalog.facts": { productId?: string };
  "knowledge.autonomy.apply": { taskId?: string };
  "knowledge.autonomy.revert": { approve?: boolean; productId?: string };
}
